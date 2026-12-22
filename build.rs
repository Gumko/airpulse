use std::env;
use std::fs;
use std::path::PathBuf;

/// Zero-dependency pure-Rust Win64 COFF `.rsrc` generator that embeds `assets/logo.ico`
/// as application icon resource ID 1 (`RT_GROUP_ICON` + `RT_ICON`).
/// Works identically on both `x86_64-pc-windows-gnu` and `x86_64-pc-windows-msvc` offline.
fn main() {
    // Layered child windows require a Windows 8+ compatibility manifest.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_manifest::embed_manifest(embed_manifest::new_manifest("AirPulse.Widget"))
            .expect("embed Windows compatibility manifest");
    }
    println!("cargo:rerun-if-changed=assets/logo.ico");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if target_os != "windows" || target_arch != "x86_64" {
        return;
    }

    let ico_path = PathBuf::from("assets").join("logo.ico");
    let Ok(ico) = fs::read(&ico_path) else {
        return;
    };
    if ico.len() < 6 {
        return;
    }

    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    if count == 0 || ico.len() < 6 + count * 16 {
        return;
    }

    let mut icons: Vec<Vec<u8>> = Vec::with_capacity(count);
    let mut group_dir: Vec<u8> = Vec::with_capacity(6 + count * 14);
    group_dir.extend_from_slice(&ico[0..6]); // Reserved, Type=1, Count

    for i in 0..count {
        let e = 6 + i * 16;
        let bytes_in_res = u32::from_le_bytes([ico[e + 8], ico[e + 9], ico[e + 10], ico[e + 11]]) as usize;
        let image_off = u32::from_le_bytes([ico[e + 12], ico[e + 13], ico[e + 14], ico[e + 15]]) as usize;
        if image_off + bytes_in_res > ico.len() {
            return;
        }
        icons.push(ico[image_off..image_off + bytes_in_res].to_vec());

        // GRPICONDIRENTRY: first 12 bytes of ICONDIRENTRY + u16 resource ID (1..=count)
        group_dir.extend_from_slice(&ico[e..e + 12]);
        group_dir.extend_from_slice(&((i + 1) as u16).to_le_bytes());
    }

    let rsrc_obj = build_rsrc_coff_x64(&icons, &group_dir);
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let obj_path = out_dir.join("airpulse_icon.o");
    fs::write(&obj_path, rsrc_obj).expect("failed to write airpulse_icon.o");
    println!("cargo:rustc-link-arg={}", obj_path.display());
}

fn push_dir_header(buf: &mut Vec<u8>, id_entries: u16) {
    buf.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    buf.extend_from_slice(&0u32.to_le_bytes()); // TimeDateStamp
    buf.extend_from_slice(&0u16.to_le_bytes()); // MajorVersion
    buf.extend_from_slice(&0u16.to_le_bytes()); // MinorVersion
    buf.extend_from_slice(&0u16.to_le_bytes()); // NumberOfNamedEntries
    buf.extend_from_slice(&id_entries.to_le_bytes());
}

fn push_dir_entry(buf: &mut Vec<u8>, id: u32, offset: u32, is_dir: bool) {
    buf.extend_from_slice(&id.to_le_bytes());
    let val = if is_dir { offset | 0x8000_0000 } else { offset };
    buf.extend_from_slice(&val.to_le_bytes());
}

fn align4(v: usize) -> usize {
    (v + 3) & !3
}

fn build_rsrc_coff_x64(icons: &[Vec<u8>], group_dir: &[u8]) -> Vec<u8> {
    let n = icons.len();

    // Compute exact offsets within `.rsrc`
    let root_off = 0usize;
    let type_icon_off = root_off + 16 + 2 * 8; // 32
    let type_group_off = type_icon_off + 16 + n * 8;
    let lang_icons_base = type_group_off + 16 + 8;
    let lang_group_off = lang_icons_base + n * (16 + 8);
    let data_entries_icons_base = lang_group_off + 16 + 8;
    let data_entry_group_off = data_entries_icons_base + n * 16;

    let mut payload_cursor = align4(data_entry_group_off + 16);
    let mut icon_payload_offs = Vec::with_capacity(n);
    for icon in icons {
        icon_payload_offs.push(payload_cursor);
        payload_cursor = align4(payload_cursor + icon.len());
    }
    let group_payload_off = payload_cursor;
    let rsrc_total_len = align4(group_payload_off + group_dir.len());

    let mut rsrc = Vec::with_capacity(rsrc_total_len);
    let mut reloc_offs: Vec<u32> = Vec::with_capacity(n + 1);

    // 1. Root directory: RT_ICON (3) and RT_GROUP_ICON (14)
    push_dir_header(&mut rsrc, 2);
    push_dir_entry(&mut rsrc, 3, type_icon_off as u32, true);
    push_dir_entry(&mut rsrc, 14, type_group_off as u32, true);

    // 2. RT_ICON name/id directory: IDs 1..=n
    push_dir_header(&mut rsrc, n as u16);
    for i in 0..n {
        let lang_off = lang_icons_base + i * 24;
        push_dir_entry(&mut rsrc, (i + 1) as u32, lang_off as u32, true);
    }

    // 3. RT_GROUP_ICON name/id directory: ID 1
    push_dir_header(&mut rsrc, 1);
    push_dir_entry(&mut rsrc, 1, lang_group_off as u32, true);

    // 4. Language directories for each RT_ICON (0x0409 = en-US)
    for i in 0..n {
        push_dir_header(&mut rsrc, 1);
        let de_off = data_entries_icons_base + i * 16;
        push_dir_entry(&mut rsrc, 0x0409, de_off as u32, false);
    }

    // 5. Language directory for RT_GROUP_ICON
    push_dir_header(&mut rsrc, 1);
    push_dir_entry(&mut rsrc, 0x0409, data_entry_group_off as u32, false);

    // 6. IMAGE_RESOURCE_DATA_ENTRY for each RT_ICON
    for i in 0..n {
        reloc_offs.push(rsrc.len() as u32);
        rsrc.extend_from_slice(&(icon_payload_offs[i] as u32).to_le_bytes());
        rsrc.extend_from_slice(&(icons[i].len() as u32).to_le_bytes());
        rsrc.extend_from_slice(&0u32.to_le_bytes()); // CodePage
        rsrc.extend_from_slice(&0u32.to_le_bytes()); // Reserved
    }

    // 7. IMAGE_RESOURCE_DATA_ENTRY for RT_GROUP_ICON
    reloc_offs.push(rsrc.len() as u32);
    rsrc.extend_from_slice(&(group_payload_off as u32).to_le_bytes());
    rsrc.extend_from_slice(&(group_dir.len() as u32).to_le_bytes());
    rsrc.extend_from_slice(&0u32.to_le_bytes());
    rsrc.extend_from_slice(&0u32.to_le_bytes());

    // 8. Payloads (4-byte aligned)
    while rsrc.len() < icon_payload_offs[0] {
        rsrc.push(0);
    }
    for (i, icon) in icons.iter().enumerate() {
        debug_assert_eq!(rsrc.len(), icon_payload_offs[i]);
        rsrc.extend_from_slice(icon);
        while rsrc.len() % 4 != 0 {
            rsrc.push(0);
        }
    }
    debug_assert_eq!(rsrc.len(), group_payload_off);
    rsrc.extend_from_slice(group_dir);
    while rsrc.len() < rsrc_total_len {
        rsrc.push(0);
    }

    // Assemble Win64 COFF object
    let reloc_ptr = 60 + rsrc.len();
    let relocs_len = reloc_offs.len() * 10;
    let symtab_ptr = reloc_ptr + relocs_len;

    let mut obj = Vec::with_capacity(symtab_ptr + 18 + 4);

    // COFF File Header (20 bytes)
    obj.extend_from_slice(&0x8664u16.to_le_bytes()); // IMAGE_FILE_MACHINE_AMD64
    obj.extend_from_slice(&1u16.to_le_bytes()); // NumberOfSections
    obj.extend_from_slice(&0u32.to_le_bytes()); // TimeDateStamp
    obj.extend_from_slice(&(symtab_ptr as u32).to_le_bytes()); // PointerToSymbolTable
    obj.extend_from_slice(&1u32.to_le_bytes()); // NumberOfSymbols
    obj.extend_from_slice(&0u16.to_le_bytes()); // SizeOfOptionalHeader
    obj.extend_from_slice(&0u16.to_le_bytes()); // Characteristics

    // Section Header `.rsrc` (40 bytes)
    obj.extend_from_slice(b".rsrc\0\0\0");
    obj.extend_from_slice(&0u32.to_le_bytes()); // VirtualSize
    obj.extend_from_slice(&0u32.to_le_bytes()); // VirtualAddress
    obj.extend_from_slice(&(rsrc.len() as u32).to_le_bytes()); // SizeOfRawData
    obj.extend_from_slice(&60u32.to_le_bytes()); // PointerToRawData
    obj.extend_from_slice(&(reloc_ptr as u32).to_le_bytes()); // PointerToRelocations
    obj.extend_from_slice(&0u32.to_le_bytes()); // PointerToLinenumbers
    obj.extend_from_slice(&(reloc_offs.len() as u16).to_le_bytes()); // NumberOfRelocations
    obj.extend_from_slice(&0u16.to_le_bytes()); // NumberOfLinenumbers
    obj.extend_from_slice(&0x4000_0040u32.to_le_bytes()); // INITIALIZED_DATA | MEM_READ

    // Section Raw Data
    obj.extend_from_slice(&rsrc);

    // Relocations: IMAGE_REL_AMD64_ADDR32NB (type 3) against symbol 0 (`.rsrc`)
    for va in reloc_offs {
        obj.extend_from_slice(&va.to_le_bytes());
        obj.extend_from_slice(&0u32.to_le_bytes());
        obj.extend_from_slice(&3u16.to_le_bytes());
    }

    // Symbol Table: `.rsrc` static section symbol (18 bytes)
    obj.extend_from_slice(b".rsrc\0\0\0");
    obj.extend_from_slice(&0u32.to_le_bytes()); // Value
    obj.extend_from_slice(&1i16.to_le_bytes()); // SectionNumber = 1
    obj.extend_from_slice(&0u16.to_le_bytes()); // Type
    obj.push(3); // IMAGE_SYM_CLASS_STATIC
    obj.push(0); // NumberOfAuxSymbols

    // Empty COFF String Table (4 bytes)
    obj.extend_from_slice(&4u32.to_le_bytes());

    obj
}
