use crate::model::{AnomalyKind, AnomalySeverity, TelemetryState, now_epoch_secs};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::{Arc, Mutex, RwLock};
use windows::Win32::System::EventLog::{
    EVT_HANDLE, EVT_SUBSCRIBE_NOTIFY_ACTION, EvtClose, EvtNext, EvtQuery, EvtQueryChannelPath,
    EvtQueryReverseDirection, EvtRender, EvtRenderEventXml, EvtSubscribe,
    EvtSubscribeActionDeliver, EvtSubscribeToFutureEvents,
};
use windows::core::{PCWSTR, w};

const WLAN_CHANNEL: PCWSTR = w!("Microsoft-Windows-WLAN-AutoConfig/Operational");
const WLAN_FILTER_QUERY: PCWSTR = w!(
    "*[System[(EventID=4001 or EventID=8000 or EventID=8001 or EventID=8002 or EventID=8003 or EventID=11000 or EventID=11001 or EventID=11004 or EventID=11005 or EventID=12011)]]"
);

struct EventContext {
    state: Arc<RwLock<TelemetryState>>,
    notify_ui: Arc<dyn Fn() + Send + Sync>,
    recent_8002: Mutex<VecDeque<u64>>,
}

pub struct WlanEventWatcher {
    sub_handle: Option<EVT_HANDLE>,
    ctx_ptr: *mut EventContext,
}

unsafe impl Send for WlanEventWatcher {}

impl WlanEventWatcher {
    pub fn start(
        state: Arc<RwLock<TelemetryState>>,
        notify_ui: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let ctx = Box::new(EventContext {
            state,
            notify_ui,
            recent_8002: Mutex::new(VecDeque::with_capacity(16)),
        });
        let ctx_ptr = Box::into_raw(ctx);

        // 1. Scan recent events (last ~10 min) so existing Dual-STA / 8002 loops show up immediately
        scan_recent_events(unsafe { &*ctx_ptr });

        // 2. Subscribe to future events (push-based, 0% idle CPU)
        let sub_handle = unsafe {
            EvtSubscribe(
                None,
                None,
                WLAN_CHANNEL,
                WLAN_FILTER_QUERY,
                None,
                Some(ctx_ptr as *const c_void),
                Some(event_callback),
                EvtSubscribeToFutureEvents.0 as u32,
            )
            .ok()
        };

        Self {
            sub_handle,
            ctx_ptr,
        }
    }
}

impl Drop for WlanEventWatcher {
    fn drop(&mut self) {
        if let Some(h) = self.sub_handle.take() {
            unsafe {
                let _ = EvtClose(h);
            }
        }
        if !self.ctx_ptr.is_null() {
            unsafe {
                drop(Box::from_raw(self.ctx_ptr));
            }
            self.ctx_ptr = std::ptr::null_mut();
        }
    }
}

unsafe extern "system" fn event_callback(
    action: EVT_SUBSCRIBE_NOTIFY_ACTION,
    user_context: *const c_void,
    event: EVT_HANDLE,
) -> u32 {
    if action != EvtSubscribeActionDeliver || user_context.is_null() {
        return 0;
    }
    let ctx = unsafe { &*(user_context as *const EventContext) };
    if let Some(xml) = render_event_xml(event) {
        process_wlan_event_xml(&xml, ctx, false);
        (ctx.notify_ui)();
    }
    0
}

fn scan_recent_events(ctx: &EventContext) {
    // Query events from the last 10 minutes (600,000 ms)
    let recent_query = w!(
        "*[System[(EventID=8002 or EventID=8003 or EventID=11000 or EventID=11004 or EventID=11005) and TimeCreated[timediff(@SystemTime) <= 600000]]]"
    );
    let Ok(query_handle) = (unsafe {
        EvtQuery(
            None,
            WLAN_CHANNEL,
            recent_query,
            (EvtQueryChannelPath.0 | EvtQueryReverseDirection.0) as u32,
        )
    }) else {
        return;
    };

    let mut handles = [0isize; 16];
    let mut returned = 0u32;
    let ok = unsafe { EvtNext(query_handle, &mut handles, 1000, 0, &mut returned).is_ok() };
    if ok && returned > 0 {
        // Process oldest -> newest
        for &raw in handles[..returned as usize].iter().rev() {
            let h = EVT_HANDLE(raw);
            if let Some(xml) = render_event_xml(h) {
                process_wlan_event_xml(&xml, ctx, true);
            }
            unsafe {
                let _ = EvtClose(h);
            }
        }
    }
    unsafe {
        let _ = EvtClose(query_handle);
    }
}

fn render_event_xml(event: EVT_HANDLE) -> Option<String> {
    let mut needed = 0u32;
    let mut prop_count = 0u32;
    unsafe {
        let _ = EvtRender(
            None,
            event,
            EvtRenderEventXml.0 as u32,
            0,
            None,
            &mut needed,
            &mut prop_count,
        );
    }
    if needed == 0 || needed > 65_536 {
        return None;
    }
    let u16_len = (needed as usize / 2) + 2;
    let mut buf = vec![0u16; u16_len];
    let ok = unsafe {
        EvtRender(
            None,
            event,
            EvtRenderEventXml.0 as u32,
            (buf.len() * 2) as u32,
            Some(buf.as_mut_ptr() as *mut c_void),
            &mut needed,
            &mut prop_count,
        )
        .is_ok()
    };
    if !ok {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

pub fn parse_event_id(xml: &str) -> Option<u32> {
    let start_tag = "<EventID";
    let pos = xml.find(start_tag)?;
    let rest = &xml[pos..];
    let gt = rest.find('>')?;
    let after = &rest[gt + 1..];
    let end = after.find('<')?;
    after[..end].trim().parse::<u32>().ok()
}

pub fn parse_data_field(xml: &str, name: &str) -> Option<String> {
    let needle = format!("Name='{}'>", name);
    let needle_dq = format!("Name=\"{}\">", name);
    let (pos, len) = if let Some(p) = xml.find(&needle) {
        (p, needle.len())
    } else if let Some(p) = xml.find(&needle_dq) {
        (p, needle_dq.len())
    } else {
        return None;
    };
    let after = &xml[pos + len..];
    let end = after.find("</Data>")?;
    let val = after[..end].trim();
    if val.is_empty() {
        None
    } else {
        Some(val.to_string())
    }
}

fn process_wlan_event_xml(xml: &str, ctx: &EventContext, is_backfill: bool) {
    let Some(event_id) = parse_event_id(xml) else {
        return;
    };
    let now = now_epoch_secs();
    let iface_guid = parse_data_field(xml, "InterfaceGuid").unwrap_or_default();
    let ssid = parse_data_field(xml, "SSID").unwrap_or_default();
    let reason = parse_data_field(xml, "FailureReason")
        .or_else(|| parse_data_field(xml, "Reason"))
        .unwrap_or_default();

    let Ok(mut state) = ctx.state.write() else {
        return;
    };

    if !is_backfill {
        state.last_wlan_event_epoch = now;
        state.last_wlan_event_id = Some(event_id);
    }

    let is_secondary_iface = !iface_guid.is_empty()
        && !state.wifi.adapter_guid.is_empty()
        && !iface_guid.eq_ignore_ascii_case(&state.wifi.adapter_guid);

    match event_id {
        8002 => {
            // Connection failed — track recurrence to detect 60s Secondary STA / DualWifi loops!
            let mut is_loop = false;
            if let Ok(mut q) = ctx.recent_8002.lock() {
                while let Some(&old) = q.front() {
                    if now.saturating_sub(old) > 300 {
                        q.pop_front();
                    } else {
                        break;
                    }
                }
                q.push_back(now);
                if q.len() >= 2 {
                    is_loop = true;
                }
            }

            if is_loop || (is_secondary_iface && state.wifi.connected) {
                state.secondary_sta_loop_detected = true;
                let detail = if ssid.is_empty() {
                    format!("Event 8002{}", if is_secondary_iface { " (Secondary STA)" } else { "" })
                } else {
                    format!("Event 8002 · {}", ssid)
                };
                state.push_anomaly(
                    AnomalySeverity::Critical,
                    AnomalyKind::SecondaryStaLoop,
                    detail,
                    Some(8002),
                );
            } else if !is_backfill {
                let detail = if !reason.is_empty() {
                    format!("Event 8002 · {}", reason)
                } else {
                    format!("Event 8002 · {}", ssid)
                };
                state.push_anomaly(
                    AnomalySeverity::Warning,
                    AnomalyKind::Disconnect,
                    detail,
                    Some(8002),
                );
            }
        }
        8003 => {
            if !is_backfill {
                let detail = if !reason.is_empty() {
                    format!("Event 8003 · {}", reason)
                } else {
                    "Event 8003".to_string()
                };
                state.push_anomaly(
                    AnomalySeverity::Critical,
                    AnomalyKind::Disconnect,
                    detail,
                    Some(8003),
                );
            }
        }
        11004 | 11005 | 12011 => {
            if !is_backfill {
                let detail = if ssid.is_empty() {
                    format!("Event {}", event_id)
                } else {
                    format!("Event {} · {}", event_id, ssid)
                };
                state.push_anomaly(
                    AnomalySeverity::Warning,
                    AnomalyKind::RoamingHandoff,
                    detail,
                    Some(event_id),
                );
            }
        }
        4001 => {
            if !is_backfill {
                state.push_anomaly(
                    AnomalySeverity::Info,
                    AnomalyKind::BackgroundScanSpike,
                    "Event 4001 · WLAN AutoConfig scan".to_string(),
                    Some(4001),
                );
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_xml_event_parsing() {
        let sample = r#"<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'>
            <System><EventID>8002</EventID></System>
            <EventData>
                <Data Name='InterfaceGuid'>{d503ea74-eca3-41a3-9a60-e1d2d2c25e4a}</Data>
                <Data Name='SSID'>SUPERDUPERWIFI-6G</Data>
                <Data Name='FailureReason'>The specific network is not available.</Data>
            </EventData>
        </Event>"#;
        assert_eq!(parse_event_id(sample), Some(8002));
        assert_eq!(
            parse_data_field(sample, "SSID").as_deref(),
            Some("SUPERDUPERWIFI-6G")
        );
        assert_eq!(
            parse_data_field(sample, "InterfaceGuid").as_deref(),
            Some("{d503ea74-eca3-41a3-9a60-e1d2d2c25e4a}")
        );
    }
}
