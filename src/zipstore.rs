//! Deterministic ZIP writer/reader using only the "stored" (no compression)
//! method: entries sorted by caller, fixed 1980-01-01 timestamp, fixed
//! permissions. Same input bytes always produce the same archive bytes,
//! which is what makes skill packs hash-verifiable and reproducible.

pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, entry) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB88320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *entry = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// One file to place in the archive. `name` must be a relative POSIX path.
pub struct Entry {
    pub name: String,
    pub data: Vec<u8>,
}

const DOS_DATE_1980: u16 = 0x0021; // 1980-01-01
const DOS_TIME_ZERO: u16 = 0;
/// Central-directory external attributes for every entry pipefit writes:
/// a regular file (0o100000) with 0644 permissions, unix mode in the high
/// 16 bits. There is no local-header counterpart to reconcile this field
/// against, so `read_zip` pins it to exactly this value — anything else
/// (symlink, executable, setuid, directory, device) is rejected, because
/// extractors that trust the central directory would honor it.
const EXPECTED_EXTERNAL_ATTRS: u32 = 0o100644 << 16;
/// General-purpose flag bits pipefit packs must never carry: bit 0
/// (encrypted), bit 3 (data descriptor — sizes/CRC after the data, which
/// this reader does not parse), bit 6 (strong encryption) and bit 13
/// (masked local header values). Rejected even if local and central
/// headers agree on them.
const FORBIDDEN_FLAGS: u16 = 0x0001 | 0x0008 | 0x0040 | 0x2000;

/// Case-folded form of an entry name, for detecting names that would
/// collide (overwrite each other) on case-insensitive filesystems
/// (default Windows and macOS volumes): `A.txt` vs `a.txt`.
pub fn folded_name(name: &str) -> String {
    name.to_lowercase()
}

pub fn write_zip(entries: &[Entry]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for e in entries {
        let name = e.name.as_bytes();
        let crc = crc32(&e.data);
        let size = e.data.len() as u32;
        let offset = out.len() as u32;
        // Local file header
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 filename flag
        out.extend_from_slice(&0u16.to_le_bytes()); // method = stored
        out.extend_from_slice(&DOS_TIME_ZERO.to_le_bytes());
        out.extend_from_slice(&DOS_DATE_1980.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes()); // compressed
        out.extend_from_slice(&size.to_le_bytes()); // uncompressed
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name);
        out.extend_from_slice(&e.data);
        // Central directory header
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&DOS_TIME_ZERO.to_le_bytes());
        central.extend_from_slice(&DOS_DATE_1980.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk number
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&EXPECTED_EXTERNAL_ATTRS.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name);
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    // End of central directory
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment len
    out
}

pub struct ReadEntry {
    pub name: String,
    pub data: Vec<u8>,
}

fn u16le(b: &[u8], off: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(off)?, *b.get(off + 1)?]))
}
fn u32le(b: &[u8], off: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *b.get(off)?,
        *b.get(off + 1)?,
        *b.get(off + 2)?,
        *b.get(off + 3)?,
    ]))
}

/// Every field that appears in both the local header and the central
/// directory. The two copies must agree field for field: some extractors
/// trust the central directory, others the local headers, so any
/// disagreement (method, sizes, flags, timestamps, ...) is a smuggling
/// attempt where the two readers would extract different things.
#[derive(PartialEq)]
struct HeaderMeta {
    name: String,
    version_needed: u16,
    flags: u16,
    method: u16,
    mod_time: u16,
    mod_date: u16,
    crc: u32,
    compressed_size: u32,
    uncompressed_size: u32,
    local_offset: u32,
}

impl HeaderMeta {
    /// Name of the first field that disagrees with `other`, if any.
    fn first_mismatch(&self, other: &HeaderMeta) -> Option<&'static str> {
        if self.name != other.name {
            Some("name")
        } else if self.version_needed != other.version_needed {
            Some("version_needed")
        } else if self.flags != other.flags {
            Some("flags")
        } else if self.method != other.method {
            Some("method")
        } else if self.mod_time != other.mod_time {
            Some("mod_time")
        } else if self.mod_date != other.mod_date {
            Some("mod_date")
        } else if self.crc != other.crc {
            Some("crc")
        } else if self.compressed_size != other.compressed_size {
            Some("compressed_size")
        } else if self.uncompressed_size != other.uncompressed_size {
            Some("uncompressed_size")
        } else if self.local_offset != other.local_offset {
            Some("local_offset")
        } else {
            None
        }
    }
}

/// Reject `name` if it duplicates, or case-collides with, an earlier name.
/// Exact duplicates let a second entry shadow the first; case collisions
/// (`A.txt` vs `a.txt`) overwrite each other on case-insensitive
/// filesystems even though they coexist in the archive.
fn check_name_unique(seen: &[String], name: &str, kind: &str) -> Result<(), String> {
    for prev in seen {
        if prev == name {
            return Err(format!("duplicate {}entry rejected: {}", kind, name));
        }
        if folded_name(prev) == folded_name(name) {
            return Err(format!(
                "case-colliding {}entries rejected: {} conflicts with {} \
                 (they would overwrite each other on a case-insensitive filesystem)",
                kind, name, prev
            ));
        }
    }
    Ok(())
}

/// Read a stored-method ZIP by walking local headers. Rejects unsafe entry
/// names (absolute paths, `..`, backslashes, drive letters, Windows
/// reserved names, case-colliding names) so a hostile pack can never
/// escape or silently overwrite files in an extraction directory.
pub fn read_zip(bytes: &[u8]) -> Result<Vec<ReadEntry>, String> {
    let mut entries: Vec<ReadEntry> = Vec::new();
    let mut locals: Vec<HeaderMeta> = Vec::new();
    let mut pos = 0usize;
    loop {
        let sig = u32le(bytes, pos).ok_or("truncated archive")?;
        if sig == 0x0201_4b50 || sig == 0x0605_4b50 {
            break; // central directory / end record
        }
        if sig != 0x0403_4b50 {
            return Err(format!("bad local header signature at offset {}", pos));
        }
        let version_needed = u16le(bytes, pos + 4).ok_or("truncated header")?;
        let flags = u16le(bytes, pos + 6).ok_or("truncated header")?;
        if flags & FORBIDDEN_FLAGS != 0 {
            return Err(format!(
                "forbidden general-purpose flags {:#06x} at offset {} \
                 (encryption/data-descriptor entries are not pipefit packs)",
                flags, pos
            ));
        }
        let method = u16le(bytes, pos + 8).ok_or("truncated header")?;
        if method != 0 {
            return Err(format!(
                "unsupported compression method {} (pipefit packs are stored-only)",
                method
            ));
        }
        let mod_time = u16le(bytes, pos + 10).ok_or("truncated header")?;
        let mod_date = u16le(bytes, pos + 12).ok_or("truncated header")?;
        let crc = u32le(bytes, pos + 14).ok_or("truncated header")?;
        let compressed_size = u32le(bytes, pos + 18).ok_or("truncated header")?;
        let uncompressed_size = u32le(bytes, pos + 22).ok_or("truncated header")?;
        if compressed_size != uncompressed_size {
            return Err(format!(
                "stored entry at offset {} claims compressed size {} but \
                 uncompressed size {} (stored entries must be equal)",
                pos, compressed_size, uncompressed_size
            ));
        }
        let size = compressed_size as usize;
        let name_len = u16le(bytes, pos + 26).ok_or("truncated header")? as usize;
        let extra_len = u16le(bytes, pos + 28).ok_or("truncated header")? as usize;
        let name_start = pos + 30;
        let name_bytes = bytes
            .get(name_start..name_start + name_len)
            .ok_or("truncated entry name")?;
        let name = String::from_utf8(name_bytes.to_vec())
            .map_err(|_| "entry name is not valid UTF-8".to_string())?;
        validate_entry_name(&name)?;
        let seen: Vec<String> = entries.iter().map(|e| e.name.clone()).collect();
        check_name_unique(&seen, &name, "")?;
        let data_start = name_start + name_len + extra_len;
        let data = bytes
            .get(data_start..data_start + size)
            .ok_or("truncated entry data")?
            .to_vec();
        if crc32(&data) != crc {
            return Err(format!("CRC mismatch for entry {}", name));
        }
        locals.push(HeaderMeta {
            name: name.clone(),
            version_needed,
            flags,
            method,
            mod_time,
            mod_date,
            crc,
            compressed_size,
            uncompressed_size,
            local_offset: pos as u32,
        });
        entries.push(ReadEntry { name, data });
        pos = data_start + size;
        if entries.len() > 10_000 {
            return Err("too many entries".to_string());
        }
    }
    // Reconcile the central directory with the local headers, field for
    // field. Some extractors trust the central directory, so a pack whose
    // central directory lists extra/duplicate/traversal entries — or the
    // same entries with a different method, size, flags or external
    // attributes (e.g. symlink mode) — is a smuggling attempt
    // (audit P0-2 bypass).
    let central_start = pos;
    let mut centrals: Vec<HeaderMeta> = Vec::new();
    while u32le(bytes, pos) == Some(0x0201_4b50) {
        let version_needed = u16le(bytes, pos + 6).ok_or("truncated central header")?;
        let flags = u16le(bytes, pos + 8).ok_or("truncated central header")?;
        let method = u16le(bytes, pos + 10).ok_or("truncated central header")?;
        let mod_time = u16le(bytes, pos + 12).ok_or("truncated central header")?;
        let mod_date = u16le(bytes, pos + 14).ok_or("truncated central header")?;
        let crc = u32le(bytes, pos + 16).ok_or("truncated central header")?;
        let compressed_size = u32le(bytes, pos + 20).ok_or("truncated central header")?;
        let uncompressed_size = u32le(bytes, pos + 24).ok_or("truncated central header")?;
        let name_len = u16le(bytes, pos + 28).ok_or("truncated central header")? as usize;
        let extra_len = u16le(bytes, pos + 30).ok_or("truncated central header")? as usize;
        let comment_len = u16le(bytes, pos + 32).ok_or("truncated central header")? as usize;
        let disk_number = u16le(bytes, pos + 34).ok_or("truncated central header")?;
        let internal_attrs = u16le(bytes, pos + 36).ok_or("truncated central header")?;
        let external_attrs = u32le(bytes, pos + 38).ok_or("truncated central header")?;
        let local_offset = u32le(bytes, pos + 42).ok_or("truncated central header")?;
        let name_bytes = bytes
            .get(pos + 46..pos + 46 + name_len)
            .ok_or("truncated central entry name")?;
        let name = String::from_utf8(name_bytes.to_vec())
            .map_err(|_| "central entry name is not valid UTF-8".to_string())?;
        validate_entry_name(&name)?;
        // Central-only fields have no local counterpart to reconcile
        // against, so pin them to the only values pipefit writes. In
        // particular external_attrs carries the unix mode extractors
        // honor: anything but a plain 0644 regular file (symlink,
        // executable, setuid, device, directory) is rejected.
        if disk_number != 0 {
            return Err(format!(
                "central entry {} is on disk {} (multi-disk packs rejected)",
                name, disk_number
            ));
        }
        if internal_attrs != 0 {
            return Err(format!(
                "central entry {} has internal attributes {:#06x} (expected 0)",
                name, internal_attrs
            ));
        }
        if external_attrs != EXPECTED_EXTERNAL_ATTRS {
            return Err(format!(
                "central entry {} has external attributes {:#010x} \
                 (expected {:#010x}: regular file 0644; symlink/executable/\
                 special-file modes are rejected)",
                name, external_attrs, EXPECTED_EXTERNAL_ATTRS
            ));
        }
        let seen: Vec<String> = centrals.iter().map(|c| c.name.clone()).collect();
        check_name_unique(&seen, &name, "central ")?;
        centrals.push(HeaderMeta {
            name,
            version_needed,
            flags,
            method,
            mod_time,
            mod_date,
            crc,
            compressed_size,
            uncompressed_size,
            local_offset,
        });
        pos += 46 + name_len + extra_len + comment_len;
        if centrals.len() > 10_000 {
            return Err("too many central entries".to_string());
        }
    }
    if centrals.len() != locals.len() {
        return Err(
            "central directory does not match local headers (smuggled or missing entries)"
                .to_string(),
        );
    }
    for (local, central) in locals.iter().zip(centrals.iter()) {
        if let Some(field) = local.first_mismatch(central) {
            return Err(format!(
                "central directory does not match local headers: entry {} \
                 field {} differs between local and central headers",
                local.name, field
            ));
        }
    }
    // End-of-central-directory record must follow immediately and be last.
    if u32le(bytes, pos) != Some(0x0605_4b50) {
        return Err("missing end-of-central-directory record".to_string());
    }
    let disk_number = u16le(bytes, pos + 4).ok_or("truncated end record")?;
    let central_disk = u16le(bytes, pos + 6).ok_or("truncated end record")?;
    let count_this_disk = u16le(bytes, pos + 8).ok_or("truncated end record")? as usize;
    let count = u16le(bytes, pos + 10).ok_or("truncated end record")? as usize;
    let central_size = u32le(bytes, pos + 12).ok_or("truncated end record")? as usize;
    let central_offset = u32le(bytes, pos + 16).ok_or("truncated end record")? as usize;
    let comment_len = u16le(bytes, pos + 20).ok_or("truncated end record")? as usize;
    if disk_number != 0 || central_disk != 0 {
        return Err("end record claims a multi-disk archive (rejected)".to_string());
    }
    if count != entries.len() || count_this_disk != entries.len() {
        return Err("end record entry count mismatch".to_string());
    }
    if central_offset != central_start || central_size != pos - central_start {
        return Err("end record central directory location mismatch".to_string());
    }
    if pos + 22 + comment_len != bytes.len() {
        return Err("trailing data after end record rejected".to_string());
    }
    Ok(entries)
}

/// Windows reserved device names. Reserved in every directory, in any
/// case, and with any extension: `CON`, `con.txt` and `dir/Nul.tar.gz`
/// all name the console device on Windows and cannot be extracted as
/// regular files there. Microsoft's naming guidance also reserves the
/// superscript forms `COM¹`–`COM³` / `LPT¹`–`LPT³` (Windows treats
/// those superscript digits as digits), and the DOS device list
/// (`RtlIsDosDeviceName_U`, Windows 8+) adds the console stream names
/// `CONIN$` / `CONOUT$`.
fn is_windows_reserved(component: &str) -> bool {
    let stem = component.split('.').next().unwrap_or("");
    let upper = stem.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    for prefix in ["COM", "LPT"] {
        if let Some(rest) = upper.strip_prefix(prefix) {
            let mut chars = rest.chars();
            if let (Some(digit), None) = (chars.next(), chars.next()) {
                return matches!(digit, '1'..='9' | '¹' | '²' | '³');
            }
        }
    }
    false
}

pub fn validate_entry_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("empty entry name".to_string());
    }
    if name.starts_with('/') || name.starts_with('\\') {
        return Err(format!("absolute entry path rejected: {}", name));
    }
    if name.contains('\\') {
        return Err(format!("backslash in entry path rejected: {}", name));
    }
    // Control chars (newline above all) corrupt the line-based
    // MANIFEST.sha256: a name containing '\n' packs fine but its own
    // manifest line splits in two, so verify then rejects the pack
    // pipefit itself produced. Reject at validate/pack/verify alike.
    // The name is escaped so the error stays one printable line.
    if name.chars().any(char::is_control) {
        return Err(format!(
            "control character in entry path rejected: {}",
            name.escape_debug()
        ));
    }
    // The rest of the Windows-illegal set ('\\' and ':' are handled
    // separately): such names validate and pack on Unix but cannot
    // be extracted on Windows at all.
    if name
        .chars()
        .any(|c| matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
    {
        return Err(format!(
            "Windows-illegal character in entry path rejected: {}",
            name
        ));
    }
    if name.len() >= 2 && name.as_bytes()[1] == b':' {
        return Err(format!("drive-letter entry path rejected: {}", name));
    }
    for part in name.split('/') {
        if part.is_empty() {
            return Err(format!(
                "empty path component (leading/trailing/doubled '/') rejected: {}",
                name
            ));
        }
        if part == ".." || part == "." {
            return Err(format!("path traversal rejected: {}", name));
        }
        // Windows strips trailing dots and spaces from each component,
        // so ".. " or "..." would collapse toward a parent reference and
        // "file.txt " would collide with "file.txt" on extraction.
        if part.ends_with('.') || part.ends_with(' ') {
            return Err(format!(
                "path component ending in '.' or ' ' rejected (Windows strips them): {}",
                name
            ));
        }
        // ':' starts an NTFS alternate data stream ("file.txt:hidden").
        if part.contains(':') {
            return Err(format!(
                "colon in entry path rejected (NTFS alternate data stream): {}",
                name
            ));
        }
        if is_windows_reserved(part) {
            return Err(format!("Windows reserved device name rejected: {}", name));
        }
    }
    Ok(())
}

/// Chinese rendering of a zipstore error string (English originals
/// stay in JSON; this feeds human output). Pattern-based so the
/// error type stays a plain String everywhere.
pub fn localize_error(en: &str) -> String {
    // (English prefix, Chinese prefix) — remainder kept verbatim.
    const PREFIXES: &[(&str, &str)] = &[
        ("duplicate ", "重复条目被拒绝："),
        ("case-colliding ", "大小写冲突的条目被拒绝："),
        (
            "bad local header signature at offset ",
            "本地头签名错误，偏移 ",
        ),
        ("forbidden general-purpose flags ", "禁止的通用标志 "),
        ("unsupported compression method ", "不支持的压缩方法 "),
        ("stored entry at offset ", "存储条目偏移 "),
        ("CRC mismatch for entry ", "条目 CRC 不匹配："),
        ("central entry ", "中央目录条目 "),
        (
            "central directory does not match local headers: entry ",
            "中央目录与本地头不一致：条目 ",
        ),
        ("absolute entry path rejected: ", "拒绝绝对条目路径："),
        (
            "backslash in entry path rejected: ",
            "拒绝条目路径中的反斜杠：",
        ),
        (
            "drive-letter entry path rejected: ",
            "拒绝带盘符的条目路径：",
        ),
        ("empty path component", "拒绝空路径组件"),
        ("path traversal rejected: ", "拒绝路径穿越："),
        (
            "path component ending in",
            "拒绝以 '.' 或空格结尾的路径组件",
        ),
        ("colon in entry path rejected", "拒绝条目路径中的冒号"),
        (
            "Windows reserved device name rejected: ",
            "拒绝 Windows 保留设备名：",
        ),
        (
            "control character in entry path rejected: ",
            "拒绝条目路径中的控制字符：",
        ),
        (
            "Windows-illegal character in entry path rejected: ",
            "拒绝条目路径中的 Windows 非法字符：",
        ),
    ];
    const EXACT: &[(&str, &str)] = &[
        ("truncated header", "文件头被截断"),
        ("truncated end record", "结束记录被截断"),
        ("too many entries", "条目太多"),
        ("too many central entries", "中央目录条目太多"),
        (
            "missing end-of-central-directory record",
            "缺少中央目录结束记录",
        ),
        (
            "end record claims a multi-disk archive (rejected)",
            "结束记录声称是多磁盘压缩包（已拒绝）",
        ),
        ("end record entry count mismatch", "结束记录的条目数不匹配"),
        (
            "end record central directory location mismatch",
            "结束记录的中央目录位置不匹配",
        ),
        (
            "trailing data after end record rejected",
            "拒绝结束记录之后的尾随数据",
        ),
        ("empty entry name", "条目名为空"),
    ];
    for (e, z) in EXACT {
        if en == *e {
            return z.to_string();
        }
    }
    for (e, z) in PREFIXES {
        if let Some(rest) = en.strip_prefix(e) {
            let rest = rest
                .replace("entry rejected: ", "")
                .replace("entries rejected: ", "")
                .replace(" conflicts with ", " 与 ")
                .replace(
                    " (they would overwrite each other on a case-insensitive filesystem)",
                    " 冲突（在大小写不敏感的文件系统上会互相覆盖）",
                )
                .replace(
                    " (pipefit packs are stored-only)",
                    "（pipefit 包只用存储方式）",
                )
                .replace(
                    " (encryption/data-descriptor entries are not pipefit packs)",
                    "（加密/数据描述符条目不是 pipefit 包）",
                );
            return format!("{}{}", z, rest);
        }
    }
    en.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crc32_known() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }
    #[test]
    fn roundtrip_and_deterministic() {
        let entries = vec![
            Entry {
                name: "SKILL.md".into(),
                data: b"# hi\n".to_vec(),
            },
            Entry {
                name: "references/notes.md".into(),
                data: vec![7u8; 1000],
            },
        ];
        let a = write_zip(&entries);
        let b = write_zip(&entries);
        assert_eq!(a, b, "same input must produce identical bytes");
        let read = read_zip(&a).unwrap();
        assert_eq!(read.len(), 2);
        assert_eq!(read[0].name, "SKILL.md");
        assert_eq!(read[1].data.len(), 1000);
    }
    #[test]
    fn rejects_duplicate_entries() {
        // Audit P0-2: a second same-name entry must not slip past verify.
        let entries = vec![
            Entry {
                name: "SKILL.md".into(),
                data: b"good".to_vec(),
            },
            Entry {
                name: "SKILL.md".into(),
                data: b"evil".to_vec(),
            },
        ];
        assert!(read_zip(&write_zip(&entries)).is_err());
    }
    #[test]
    fn rejects_central_directory_smuggling() {
        // Local headers list one good file; central directory claims an
        // extra traversal entry. Extractors that trust the central
        // directory would write it out — verify must reject (audit P0-2).
        let entries = vec![Entry {
            name: "SKILL.md".into(),
            data: b"good".to_vec(),
        }];
        let mut zip = write_zip(&entries);
        // Append a fake central header for ../evil before the EOCD by
        // rebuilding: take locals+central from a 2-entry archive instead.
        let two = vec![
            Entry {
                name: "SKILL.md".into(),
                data: b"good".to_vec(),
            },
            Entry {
                name: "../evil.txt".into(),
                data: b"evil".to_vec(),
            },
        ];
        let zip2 = write_zip(&two);
        // Splice: locals of `zip` + central/EOCD of `zip2` is inconsistent
        // on purpose; any mismatch must be rejected.
        let central_at = zip
            .windows(4)
            .position(|w| w == 0x0201_4b50u32.to_le_bytes())
            .unwrap();
        let central2_at = zip2
            .windows(4)
            .position(|w| w == 0x0201_4b50u32.to_le_bytes())
            .unwrap();
        zip.truncate(central_at);
        zip.extend_from_slice(&zip2[central2_at..]);
        assert!(read_zip(&zip).is_err());
        // Trailing garbage after EOCD also rejected.
        let mut good = write_zip(&entries);
        good.extend_from_slice(b"trailing");
        assert!(read_zip(&good).is_err());
    }
    #[test]
    fn rejects_traversal() {
        assert!(validate_entry_name("../evil").is_err());
        assert!(validate_entry_name("/etc/passwd").is_err());
        assert!(validate_entry_name("a/../../b").is_err());
        assert!(validate_entry_name("ok/file.md").is_ok());
    }

    fn one_entry_zip() -> Vec<u8> {
        write_zip(&[Entry {
            name: "SKILL.md".into(),
            data: b"good".to_vec(),
        }])
    }

    fn central_offset(zip: &[u8]) -> usize {
        zip.windows(4)
            .position(|w| w == 0x0201_4b50u32.to_le_bytes())
            .unwrap()
    }

    #[test]
    fn rejects_central_local_field_mismatches() {
        // Every field duplicated in local + central headers must agree;
        // extractors disagree about which copy to trust, so a mismatch in
        // any of them is a smuggling attempt. Mutate one central field at
        // a time and require rejection naming that field.
        // (offset within central header, bytes to write, field name)
        let cases: &[(usize, &[u8], &str)] = &[
            (6, &21u16.to_le_bytes(), "version_needed"),
            (8, &0u16.to_le_bytes(), "flags"), // local has UTF-8 flag 0x0800
            (10, &8u16.to_le_bytes(), "method"), // central claims deflate
            (12, &1u16.to_le_bytes(), "mod_time"),
            (14, &0x0022u16.to_le_bytes(), "mod_date"),
            (16, &0xDEAD_BEEFu32.to_le_bytes(), "crc"),
            (20, &5u32.to_le_bytes(), "compressed_size"),
            (24, &999u32.to_le_bytes(), "uncompressed_size"),
            (42, &1u32.to_le_bytes(), "local_offset"),
        ];
        for (off, bytes, field) in cases {
            let mut zip = one_entry_zip();
            let at = central_offset(&zip) + off;
            zip[at..at + bytes.len()].copy_from_slice(bytes);
            let err = read_zip(&zip).err().expect("mismatch must be rejected");
            assert!(
                err.contains(field),
                "field {}: error should name it, got: {}",
                field,
                err
            );
        }
        // Local-only mutation of uncompressed_size is caught the same way.
        let mut zip = one_entry_zip();
        zip[22..26].copy_from_slice(&999u32.to_le_bytes());
        assert!(read_zip(&zip).is_err());
        // Both copies lying consistently about uncompressed_size still
        // fails: stored entries must have compressed == uncompressed.
        let mut zip = one_entry_zip();
        let c = central_offset(&zip);
        zip[22..26].copy_from_slice(&999u32.to_le_bytes());
        zip[c + 24..c + 28].copy_from_slice(&999u32.to_le_bytes());
        assert!(read_zip(&zip).is_err());
        // Both copies agreeing on a forbidden flag (data descriptor /
        // encryption) is still not a pipefit pack.
        for flag in [0x0801u16, 0x0808, 0x0840, 0x2800] {
            let mut zip = one_entry_zip();
            let c = central_offset(&zip);
            zip[6..8].copy_from_slice(&flag.to_le_bytes());
            zip[c + 8..c + 10].copy_from_slice(&flag.to_le_bytes());
            assert!(
                read_zip(&zip).is_err(),
                "flag {:#06x} must be rejected",
                flag
            );
        }
    }

    #[test]
    fn rejects_central_only_field_smuggling() {
        // external_attrs has no local counterpart: pin it. A symlink mode
        // (0o120777), an executable, or setuid in the central directory
        // must not survive verify even though local headers look clean.
        for mode in [0o120777u32, 0o100755, 0o104644, 0o040755, 0o020644, 0] {
            let mut zip = one_entry_zip();
            let at = central_offset(&zip) + 38;
            zip[at..at + 4].copy_from_slice(&(mode << 16).to_le_bytes());
            let err = read_zip(&zip).err().expect("ext_attr must be rejected");
            assert!(
                err.contains("external attributes"),
                "mode {:o}: {}",
                mode,
                err
            );
        }
        // Disk number / internal attributes are pinned to 0 too.
        let mut zip = one_entry_zip();
        let at = central_offset(&zip) + 34;
        zip[at..at + 2].copy_from_slice(&1u16.to_le_bytes());
        assert!(read_zip(&zip).is_err());
        let mut zip = one_entry_zip();
        let at = central_offset(&zip) + 36;
        zip[at..at + 2].copy_from_slice(&1u16.to_le_bytes());
        assert!(read_zip(&zip).is_err());
    }

    #[test]
    fn rejects_case_colliding_entries() {
        // A.txt and a.txt coexist on Linux but overwrite each other on
        // case-insensitive filesystems (Windows/macOS defaults).
        for names in [
            vec!["A.txt", "a.txt"],
            vec!["Dir/Notes.md", "dir/notes.md"],
            vec!["SKILL.md", "skill.md"],
        ] {
            let entries: Vec<Entry> = names
                .iter()
                .map(|n| Entry {
                    name: n.to_string(),
                    data: b"x".to_vec(),
                })
                .collect();
            let err = read_zip(&write_zip(&entries))
                .err()
                .expect("case collision must be rejected");
            assert!(err.contains("case-colliding"), "{}", err);
        }
        // Distinct names that merely share a prefix are fine.
        let entries = vec![
            Entry {
                name: "A.txt".into(),
                data: b"x".to_vec(),
            },
            Entry {
                name: "AB.txt".into(),
                data: b"y".to_vec(),
            },
        ];
        assert!(read_zip(&write_zip(&entries)).is_ok());
    }

    #[test]
    fn rejects_windows_reserved_names() {
        for bad in [
            "CON",
            "con.txt",
            "PRN.md",
            "aux",
            "NUL.txt",
            "COM1",
            "com9.txt",
            "LPT1.log",
            "lpt9",
            "dir/CON.txt",
            "dir/sub/Nul.tar.gz",
            "Com3.md",
            // Superscript-digit forms are reserved too (Microsoft
            // naming guidance): Windows reads ¹²³ as digits here.
            "COM¹.txt",
            "com²",
            "LPT³.log",
            "dir/lpt¹.md",
            // Console stream device names (Windows 8+ DOS device list).
            "CONIN$",
            "conin$.txt",
            "CONOUT$",
            "dir/ConOut$.md",
        ] {
            assert!(
                validate_entry_name(bad).is_err(),
                "{} must be rejected",
                bad
            );
        }
        for ok in [
            "console.txt",
            "com10.txt",
            "com0.txt",
            "lpt0.md",
            "contact.md",
            "com⁴.txt",
            "conin.txt",
            "console$.txt",
            "dir/auxiliary.md",
            "SKILL.md",
            "references/notes.md",
        ] {
            assert!(validate_entry_name(ok).is_ok(), "{} must be allowed", ok);
        }
        // And through the full reader, not just the name validator.
        let entries = vec![Entry {
            name: "CON.txt".into(),
            data: b"x".to_vec(),
        }];
        assert!(read_zip(&write_zip(&entries)).is_err());
    }

    #[test]
    fn rejects_windows_stripped_and_ads_components() {
        for bad in [
            ".. /evil",
            "file.txt ",
            "file.",
            "a//b",
            "a/",
            "a/b:c",
            "...",
        ] {
            assert!(
                validate_entry_name(bad).is_err(),
                "{:?} must be rejected",
                bad
            );
        }
    }

    #[test]
    fn rejects_control_and_windows_illegal_chars() {
        // A newline in a file name used to validate and pack, then
        // fail pipefit's own verify (the line-based manifest split
        // the name in two). Windows-illegal chars packed on Unix
        // but could not be extracted on Windows.
        for bad in [
            "references/line1\nline2.md",
            "a\rb.md",
            "a\tb.md",
            "a\u{7f}b.md",
            "references/what?.md",
            "a<b>.md",
            "a>b.md",
            "say \"hi\".md",
            "a|b.md",
            "star*.md",
            "dir/name?.txt",
        ] {
            assert!(
                validate_entry_name(bad).is_err(),
                "{:?} must be rejected",
                bad
            );
        }
        for ok in [
            "references/notes.md",
            "a+b (1).md",
            "中文 说明.md",
            "file-name_v2.final.md",
        ] {
            assert!(validate_entry_name(ok).is_ok(), "{} must be allowed", ok);
        }
        // Through the full reader too, not just the name validator.
        let entries = vec![Entry {
            name: "references/line1\nline2.md".into(),
            data: b"x".to_vec(),
        }];
        assert!(read_zip(&write_zip(&entries)).is_err());
        // Chinese rendering exists for both new errors.
        assert!(localize_error(&validate_entry_name("a\nb").unwrap_err())
            .starts_with("拒绝条目路径中的控制字符"));
        assert!(localize_error(&validate_entry_name("a?b").unwrap_err())
            .starts_with("拒绝条目路径中的 Windows 非法字符"));
    }
}
