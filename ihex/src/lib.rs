// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

#[derive(Debug)]
pub struct IhexError {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for IhexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.line, self.message)
    }
}

impl std::error::Error for IhexError {}

pub fn emit(segments: &[(u32, Vec<u8>)]) -> Result<String, IhexError> {
    let mut segs: Vec<(u32, &[u8])> = segments.iter().map(|(a, d)| (*a, d.as_slice())).collect();
    segs.sort_by_key(|(a, _)| *a);
    for w in segs.windows(2) {
        let (a1, d1) = &w[0];
        let (a2, _) = &w[1];
        if (*a2 as u64) < (*a1 as u64 + d1.len() as u64) {
            return Err(IhexError { line: 0, message: format!("overlapping segments at 0x{a2:x}") });
        }
    }
    let mut out = String::new();
    let mut base: Option<u32> = None;
    for (addr, data) in &segs {
        for (offset, chunk) in data.chunks(16).enumerate() {
            let chunk_addr = addr + offset as u32 * 16;
            let high = chunk_addr >> 16;
            if base != Some(high) {
                let rec = [2u8, 0, 0, 4, (high >> 8) as u8, high as u8];
                out.push_str(&format!(":{:02X}{:04X}{:02X}{:04X}{:02X}\n", 2, 0, 4, high & 0xFFFF, checksum(&rec)));
                base = Some(high);
            }
            let mut record = Vec::new();
            record.push(chunk.len() as u8);
            record.extend_from_slice(&(chunk_addr as u16).to_be_bytes());
            record.push(0);
            record.extend_from_slice(chunk);
            out.push(':');
            for &b in &record {
                out.push_str(&format!("{b:02X}"));
            }
            out.push_str(&format!("{:02X}\n", checksum(&record)));
        }
    }
    out.push_str(":00000001FF\n");
    Ok(out)
}

pub fn parse(text: &str) -> Result<Vec<(u32, Vec<u8>)>, IhexError> {
    let mut base: u32 = 0;
    let mut chunks: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut saw_eof = false;
    for (i, raw) in text.lines().enumerate() {
        let line = i + 1;
        if raw.trim().is_empty() {
            continue;
        }
        if saw_eof {
            return Err(IhexError { line, message: "data after EOF record".into() });
        }
        if !raw.starts_with(':') {
            return Err(IhexError { line, message: "record must start with ':'".into() });
        }
        let body = &raw[1..];
        let len = hex_byte(body, 0, line)? as usize;
        let addr = ((hex_byte(body, 2, line)? as u16) << 8) | hex_byte(body, 4, line)? as u16;
        let rectype = hex_byte(body, 6, line)?;
        if body.len() != 8 + 2 * len + 2 {
            return Err(IhexError { line, message: format!("record length mismatch: declared {len} data bytes") });
        }
        let mut record = Vec::new();
        record.push(len as u8);
        record.extend_from_slice(&addr.to_be_bytes());
        record.push(rectype);
        for j in 0..len {
            record.push(hex_byte(body, 8 + 2 * j, line)?);
        }
        let csum = hex_byte(body, 8 + 2 * len, line)?;
        if checksum(&record) != csum {
            return Err(IhexError { line, message: format!("bad checksum: expected {:02X}, got {:02X}", checksum(&record), csum) });
        }
        match rectype {
            0x00 => chunks.push(((base | addr as u32), record[4..].to_vec())),
            0x01 => saw_eof = true,
            0x04 => {
                if len != 2 {
                    return Err(IhexError { line, message: format!("type 04 record must have 2 data bytes, got {len}") });
                }
                let v = ((record[4] as u32) << 8) | record[5] as u32;
                base = v << 16;
            }
            other => return Err(IhexError { line, message: format!("unsupported record type {other:02X}") }),
        }
    }
    let mut segs: Vec<(u32, Vec<u8>)> = Vec::new();
    chunks.sort_by_key(|(a, _)| *a);
    for (addr, data) in chunks {
        if let Some(last) = segs.last_mut() {
            let last_end = last.0 + last.1.len() as u32;
            if addr < last_end {
                return Err(IhexError { line: 0, message: format!("overlapping data at 0x{addr:x}") });
            }
            if addr == last_end {
                last.1.extend_from_slice(&data);
                continue;
            }
        }
        segs.push((addr, data));
    }
    Ok(segs)
}

fn checksum(record: &[u8]) -> u8 {
    let sum: u32 = record.iter().map(|&b| b as u32).sum();
    (0u32.wrapping_sub(sum) & 0xFF) as u8
}

fn hex_byte(text: &str, pos: usize, line: usize) -> Result<u8, IhexError> {
    let s = text
        .get(pos..pos + 2)
        .ok_or_else(|| IhexError { line, message: "record too short".into() })?;
    u8::from_str_radix(s, 16)
        .map_err(|_| IhexError { line, message: format!("invalid hex `{s}`") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emit_round_trip() {
        let segs = vec![(0u32, vec![1, 2, 3, 4]), (0x80u32, b"abcd".to_vec())];
        let hex = emit(&segs).unwrap();
        assert_eq!(parse(&hex).unwrap(), segs);
    }

    #[test]
    fn round_trip_above_64k() {
        let segs = vec![(0x1F000u32, vec![0xAA, 0xBB, 0xCC, 0xDD])];
        let hex = emit(&segs).unwrap();
        assert!(hex.contains(":020000040001"), "must use extended linear address records:\n{hex}");
        assert_eq!(parse(&hex).unwrap(), segs);
    }

    #[test]
    fn checksum_is_correct() {
        let segs = vec![(0u32, vec![0xAA, 0xBB])];
        let hex = emit(&segs).unwrap();
        // data record `:02000000AABB99`: bytes 02 00 00 00 AA BB sum to 0x67,
        // checksum 0x99 is the two's complement.
        assert!(hex.contains(":02000000AABB99"), "got:\n{hex}");
    }

    #[test]
    fn parse_rejects_bad_checksum() {
        let err = parse(":00000001FE\n").unwrap_err();
        assert!(err.message.contains("checksum"));
    }

    #[test]
    fn parse_rejects_unsupported_type() {
        let err = parse(":00000002FE\n").unwrap_err();
        assert!(err.message.contains("record type"));
    }

    #[test]
    fn parse_rejects_overlap() {
        // record 1: 4 bytes at 0x0000..0x0004; record 2: 3 bytes at 0x0002..0x0005 (overlaps)
        let err = parse(":0400000000010203F6\n:03000200040506EC\n").unwrap_err();
        assert!(err.message.contains("overlap"));
    }

    #[test]
    fn emit_rejects_overlap() {
        let segs = vec![(0u32, vec![1, 2, 3, 4]), (2u32, vec![5, 6])];
        assert!(emit(&segs).is_err());
    }

    #[test]
    fn round_trip_multi_chunk() {
        let long: Vec<u8> = (0..32).map(|i| i as u8).collect();
        let segs = vec![
            (0x0080u32, long),
            (0xFFF0u32, vec![0x11u8; 32]),
        ];
        let hex = emit(&segs).unwrap();
        assert!(hex.contains(":020000040001"), "must re-emit type-04 mid-segment:\n{hex}");
        assert_eq!(parse(&hex).unwrap(), segs);
    }

    #[test]
    fn parse_rejects_short_type04() {
        // len=1 and len=0 type-04 records with valid checksums must error, not panic
        let err = parse(":0100000400FB\n").unwrap_err();
        assert!(err.message.contains("must have 2"), "got: {}", err.message);
        assert!(parse(":0000000400FC\n").is_err());
    }

    #[test]
    fn parse_rejects_length_mismatch() {
        // valid len=2 record plus one stray trailing hex byte
        let err = parse(":020000000000FE00\n").unwrap_err();
        assert!(err.message.contains("length"), "got: {}", err.message);
    }
}
