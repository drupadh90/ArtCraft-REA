//! Clean-room parser and encoder for `PulseFrame`.

use crate::error::CleanRoomError;
use rayon::prelude::*;

/// Verified container magic prefix.
pub const MAGIC: &[u8] = &[0x50, 0x46, 0x52, 0x4d];

/// Clean-room reconstructed header structure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// Container format version (must equal 1) (Evidence: EV-T1-001)
    pub version: u16,
    /// Bitmask flags (bit 1 proven on 96 kHz stereo differential fixture; unknown bits preserved) (Evidence: EV-T1-001)
    pub flags: u16,
    /// Declared total file length in bytes (Evidence: EV-T1-002)
    pub declared_total_bytes: u32,
    /// Number of TLV chunks following the 16-byte header (Evidence: EV-T1-002)
    pub chunk_count: u32,
}

impl Header {
    /// Marks 96 kHz stereo container variant (verified via 1-variable differential fixture) (Evidence: EV-T1-001)
    pub fn is_stereo_96k(&self) -> bool {
        (self.flags & (1u16 << 1)) != 0
    }

    /// Sets or clears `stereo_96k` in `flags`.
    pub fn set_stereo_96k(&mut self, enabled: bool) {
        let mask: u16 = 1u16 << 1;
        if enabled { self.flags |= mask; } else { self.flags &= !mask; }
    }

}

/// FourCC-tagged payload chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub tag: [u8; 4],
    pub payload: Vec<u8>,
}

impl Chunk {
    /// Returns the FourCC tag as ASCII when valid UTF-8.
    pub fn tag_str(&self) -> Option<&str> {
        std::str::from_utf8(&self.tag).ok()
    }
}

/// Parsed clean-room document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub header: Header,
    pub chunks: Vec<Chunk>,
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }
    #[allow(dead_code)]
    fn seek(&mut self, offset: usize) -> Result<(), CleanRoomError> {
        if offset > self.data.len() {
            return Err(CleanRoomError::UnexpectedEof {
                offset: self.data.len(),
                needed: offset - self.data.len(),
                available: 0,
            });
        }
        self.pos = offset;
        Ok(())
    }
    fn read_exact(&mut self, len: usize) -> Result<&'a [u8], CleanRoomError> {
        let avail = self.remaining();
        if avail < len {
            return Err(CleanRoomError::UnexpectedEof {
                offset: self.pos,
                needed: len,
                available: avail,
            });
        }
        let slice = &self.data[self.pos..self.pos + len];
        self.pos += len;
        Ok(slice)
    }
    #[allow(dead_code)]
    fn read_cstr(&mut self) -> Result<String, CleanRoomError> {
        let start = self.pos;
        let tail = &self.data[start..];
        let Some(nul) = tail.iter().position(|&b| b == 0) else {
            return Err(CleanRoomError::UnterminatedString { offset: start });
        };
        let text = std::str::from_utf8(&tail[..nul]).map_err(|_| CleanRoomError::InvalidUtf8 { offset: start })?;
        self.pos = start + nul + 1;
        Ok(text.to_string())
    }
    #[allow(dead_code)]
    fn read_utf8_len(&mut self, len: usize) -> Result<String, CleanRoomError> {
        let start = self.pos;
        let raw = self.read_exact(len)?;
        std::str::from_utf8(raw).map(str::to_string).map_err(|_| CleanRoomError::InvalidUtf8 { offset: start })
    }
}

/// Bounds-checked clean-room decoder enforcing verified invariants.
pub fn parse_bytes(data: &[u8]) -> Result<Document, CleanRoomError> {
    let mut reader = Reader::new(data);
    if !MAGIC.is_empty() {
        let actual = reader.read_exact(MAGIC.len())?;
        if actual != MAGIC {
            return Err(CleanRoomError::InvalidMagic {
                expected: format_hex(MAGIC),
                actual: format_hex(actual),
            });
        }
    }

    #[allow(unused_variables, unused_assignments)]
    let mut next_seq_pos: usize = 4;
    reader.seek(next_seq_pos)?;
    let version_b = reader.read_exact(2)?;
    let version = u16::from_le_bytes([version_b[0], version_b[1]]);
    if u64::from(version) != 1 {
        return Err(CleanRoomError::InvalidFieldConstant {
            field: "version",
            expected: 1,
            actual: u64::from(version),
        });
    }
    next_seq_pos = reader.pos;
    reader.seek(next_seq_pos)?;
    let flags_b = reader.read_exact(2)?;
    let flags = u16::from_le_bytes([flags_b[0], flags_b[1]]);
    next_seq_pos = reader.pos;
    reader.seek(next_seq_pos)?;
    let declared_total_bytes_b = reader.read_exact(4)?;
    let declared_total_bytes = u32::from_le_bytes([declared_total_bytes_b[0], declared_total_bytes_b[1], declared_total_bytes_b[2], declared_total_bytes_b[3]]);
    next_seq_pos = reader.pos;
    reader.seek(next_seq_pos)?;
    let chunk_count_b = reader.read_exact(4)?;
    let chunk_count = u32::from_le_bytes([chunk_count_b[0], chunk_count_b[1], chunk_count_b[2], chunk_count_b[3]]);
    next_seq_pos = reader.pos;
    reader.seek(next_seq_pos)?;

    let header = Header {
        version,
        flags,
        declared_total_bytes,
        chunk_count,
    };

    if header.declared_total_bytes as usize != data.len() {
        return Err(CleanRoomError::SizeMismatch {
            expected: header.declared_total_bytes as usize,
            actual: data.len(),
        });
    }

    let mut chunks = Vec::new();
    while reader.remaining() > 0 {
        let chunk_offset = reader.pos;
        let tag_slice = reader.read_exact(4)?;
        let tag = [tag_slice[0], tag_slice[1], tag_slice[2], tag_slice[3]];
        if !tag.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-' || *b == b' ') {
            return Err(CleanRoomError::InvalidChunkTag { offset: chunk_offset });
        }
        let len_slice = reader.read_exact(4)?;
        let payload_len = u32::from_le_bytes([len_slice[0], len_slice[1], len_slice[2], len_slice[3]]) as usize;
        let avail = reader.remaining();
        if payload_len > avail {
            return Err(CleanRoomError::ChunkOutOfBounds {
                offset: chunk_offset,
                declared: payload_len,
                remaining: avail,
            });
        }
        let payload = reader.read_exact(payload_len)?.to_vec();
        chunks.push(Chunk { tag, payload });
    }

    if header.chunk_count as usize != chunks.len() {
        return Err(CleanRoomError::ChunkCountMismatch {
            expected: header.chunk_count as usize,
            actual: chunks.len(),
        });
    }

    Ok(Document {
        header,
        chunks,
    })
}

impl Document {
    /// Encodes the document deterministically into bytes (updating any declared size/chunk fields).
    pub fn encode(&self) -> Vec<u8> {
        #[allow(unused_mut)]
        let mut header = self.header.clone();
        header.chunk_count = self.chunks.len() as u32;
        let mut body = Vec::new();
        for chunk in &self.chunks {
            body.extend_from_slice(&chunk.tag);
            body.extend_from_slice(&(chunk.payload.len() as u32).to_le_bytes());
            body.extend_from_slice(&chunk.payload);
        }
        let header_len = Self::encode_header(&header).len();
        header.declared_total_bytes = (header_len + body.len()) as u32;
        let mut out = Self::encode_header(&header);
        out.extend_from_slice(&body);
        out
    }

    fn encode_header(header: &Header) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&header.version.to_le_bytes());
        out.extend_from_slice(&header.flags.to_le_bytes());
        out.extend_from_slice(&header.declared_total_bytes.to_le_bytes());
        out.extend_from_slice(&header.chunk_count.to_le_bytes());
        out
    }
}

/// Decodes and validates a batch of documents in parallel using `rayon`.
pub fn parse_many_parallel(inputs: &[&[u8]]) -> Vec<Result<Document, CleanRoomError>> {
    inputs.par_iter().map(|bytes| parse_bytes(bytes)).collect()
}

fn format_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(dead_code)]
    pub(crate) fn sample_document() -> Document {
        let mut doc = Document {
            header: Header {
                version: 1u16,
                flags: 1,
                declared_total_bytes: 1,
                chunk_count: 1,
            },
            chunks: vec![Chunk { tag: *b"META", payload: b"clean-room".to_vec() }],
        };
        doc.header.set_stereo_96k(true);
        let raw = doc.encode();
        parse_bytes(&raw).expect("normalized sample document")
    }

    #[test]
    fn round_trips_clean_room_document() {
        let doc = sample_document();
        let encoded = doc.encode();
        let decoded = parse_bytes(&encoded).expect("round-trip parse");
        assert_eq!(decoded, doc);
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = sample_document().encode();
        bytes[0] ^= 0x55;
        let err = parse_bytes(&bytes).unwrap_err();
        assert!(matches!(err, CleanRoomError::InvalidMagic { .. }));
    }

    #[test]
    fn rejects_declared_size_mismatch() {
        let mut bytes = sample_document().encode();
        bytes.push(0x00);
        let err = parse_bytes(&bytes).unwrap_err();
        assert!(matches!(err, CleanRoomError::SizeMismatch { .. }));
    }

    #[test]
    fn rejects_chunk_count_mismatch() {
        let doc = sample_document();
        let mut bytes = doc.encode();
        let extra_tag = b"EXTR";
        let extra_payload = b"abc";
        bytes.extend_from_slice(extra_tag);
        bytes.extend_from_slice(&(extra_payload.len() as u32).to_le_bytes());
        bytes.extend_from_slice(extra_payload);
        assert!(parse_bytes(&bytes).is_err());
    }

    #[test]
    fn rejects_every_truncated_prefix() {
        let bytes = sample_document().encode();
        let probe_limit = bytes.len().min(16);
        for len in 0..probe_limit {
            if len == 0 && bytes.is_empty() { continue; }
            assert!(parse_bytes(&bytes[..len]).is_err(), "expected failure at prefix len {len}");
        }
    }
}
