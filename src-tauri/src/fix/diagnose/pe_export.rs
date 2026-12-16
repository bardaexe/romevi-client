// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads a data export from a Windows program's export table. Every offset and size here is
//! from Microsoft's PE/COFF format specification (the "PE Format" page of the Windows docs).

/// Where the DOS header keeps the file offset of the `PE\0\0` signature (`e_lfanew`).
const PE_SIGNATURE_POINTER: usize = 0x3c;
/// Bytes in the `PE\0\0` signature, which the COFF file header follows.
const PE_SIGNATURE_BYTES: usize = 4;
/// Offset of `NumberOfSections` in the COFF file header.
const COFF_SECTION_COUNT: usize = 2;
/// Offset of `SizeOfOptionalHeader` in the COFF file header.
const COFF_OPTIONAL_HEADER_SIZE: usize = 16;
/// Bytes in the COFF file header, which the optional header follows.
const COFF_HEADER_BYTES: usize = 20;
/// The optional header's magic number for a 64-bit program (PE32+).
const PE32_PLUS_MAGIC: u16 = 0x20b;
/// The optional header's magic number for a 32-bit program (PE32).
const PE32_MAGIC: u16 = 0x10b;
/// Offset of the data directories (the export table's is the first) in a PE32+ optional header.
const PE32_PLUS_DIRECTORIES: usize = 112;
/// Offset of the data directories in a PE32 optional header.
const PE32_DIRECTORIES: usize = 96;
/// The most sections the format allows.
const MAX_SECTIONS: usize = 96;
/// Bytes in one section header.
const SECTION_HEADER_BYTES: usize = 40;
/// Offset of `VirtualSize` in a section header.
const SECTION_VIRTUAL_SIZE: usize = 8;
/// Offset of `VirtualAddress` in a section header.
const SECTION_VIRTUAL_ADDRESS: usize = 12;
/// Offset of `SizeOfRawData` in a section header.
const SECTION_RAW_SIZE: usize = 16;
/// Offset of `PointerToRawData` in a section header.
const SECTION_RAW_POINTER: usize = 20;
/// Offset of `NumberOfNamePointers` in the export directory table.
const EXPORT_NAME_COUNT: usize = 24;
/// Offset of `ExportAddressTableRVA` in the export directory table.
const EXPORT_ADDRESS_TABLE: usize = 28;
/// Offset of `NamePointerRVA` in the export directory table.
const EXPORT_NAME_POINTERS: usize = 32;
/// Offset of `OrdinalTableRVA` in the export directory table.
const EXPORT_ORDINAL_TABLE: usize = 36;
/// The most export names read: ordinals are 16-bit, so no table holds more.
const MAX_EXPORT_NAMES: usize = 1 << 16;
/// Bytes in one entry of the name pointer table and of the export address table (a 32-bit RVA).
const RVA_BYTES: usize = 4;
/// Bytes in one entry of the ordinal table (a 16-bit ordinal).
const ORDINAL_BYTES: usize = 2;

/// The value of a 32-bit data export of a Windows program (`D3D12SDKVersion`), read from its
/// export table. `None` for another kind of file, or one that does not export `name`.
pub(crate) fn pe_export_u32(bytes: &[u8], name: &str) -> Option<u32> {
    let u16_at = |at: usize| {
        bytes
            .get(at..at.checked_add(2)?)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
    };
    let u32_at = |at: usize| {
        bytes
            .get(at..at.checked_add(4)?)
            .map(|quad| u32::from_le_bytes([quad[0], quad[1], quad[2], quad[3]]))
    };
    if bytes.get(0..2)? != b"MZ" {
        return None;
    }
    let signature = u32_at(PE_SIGNATURE_POINTER)? as usize;
    if bytes.get(signature..signature + PE_SIGNATURE_BYTES)? != b"PE\0\0" {
        return None;
    }
    let coff = signature + PE_SIGNATURE_BYTES;
    let sections = usize::from(u16_at(coff + COFF_SECTION_COUNT)?);
    let optional = coff + COFF_HEADER_BYTES;
    let directories = match u16_at(optional)? {
        PE32_PLUS_MAGIC => optional + PE32_PLUS_DIRECTORIES,
        PE32_MAGIC => optional + PE32_DIRECTORIES,
        _ => return None,
    };
    let section_table = optional + usize::from(u16_at(coff + COFF_OPTIONAL_HEADER_SIZE)?);
    let offset = |rva: u32| -> Option<usize> {
        (0..sections.min(MAX_SECTIONS)).find_map(|i| {
            let at = section_table + i * SECTION_HEADER_BYTES;
            let size = u32_at(at + SECTION_VIRTUAL_SIZE)?.max(u32_at(at + SECTION_RAW_SIZE)?);
            let virtual_address = u32_at(at + SECTION_VIRTUAL_ADDRESS)?;
            let raw = u32_at(at + SECTION_RAW_POINTER)?;
            (rva >= virtual_address
                && u64::from(rva) < u64::from(virtual_address) + u64::from(size))
            .then(|| (rva - virtual_address) as usize + raw as usize)
        })
    };
    let exports = u32_at(directories)?;
    if exports == 0 {
        return None;
    }
    let table = offset(exports)?;
    let count = u32_at(table + EXPORT_NAME_COUNT)? as usize;
    let functions = offset(u32_at(table + EXPORT_ADDRESS_TABLE)?)?;
    let names = offset(u32_at(table + EXPORT_NAME_POINTERS)?)?;
    let ordinals = offset(u32_at(table + EXPORT_ORDINAL_TABLE)?)?;
    for i in 0..count.min(MAX_EXPORT_NAMES) {
        let at = offset(u32_at(names + i * RVA_BYTES)?)?;
        let end = at + name.len();
        if bytes.get(at..end)? == name.as_bytes() && bytes.get(end) == Some(&0) {
            let ordinal = usize::from(u16_at(ordinals + i * ORDINAL_BYTES)?);
            return u32_at(offset(u32_at(functions + ordinal * RVA_BYTES)?)?);
        }
    }
    None
}
