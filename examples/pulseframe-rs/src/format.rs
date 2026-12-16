//! Clean-room parser and encoder for `PulseFrame`.

use crate::error::CleanRoomError;
use rayon::prelude::*;

/// Verified container magic prefix.
pub const MAGIC: &[u8] = &[0x50, 0x46, 0x52, 0x4d];

/// Clean-room reconstructed header structure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// Container format version (must equal 1) (Evidence: EV-001)
    pub version: u16,
    /// Bitmask flags (bit 1 observed on 96 kHz stereo exports; unknown bits preserved) (Evidence: EV-001)
    pub flags: u16,
    /// Declared total file length in bytes (Evidence: EV-002)
    pub declared_total_bytes: u32,
    /// Number of TLV chunks following the 16-byte header (Evidence: EV-002)
    pub chunk_count: u32,
}

/// FourCC-tagged payload chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub tag: [u8; 4],
    pub payload: Vec<u8>,
}

impl Chunk {
    /// Returns the FourCC tag as ASCII when valid printable ASCII.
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
}

/// Bounds-checked clean-room decoder.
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

    let version_b = reader.read_exact(2)?;
    let version = u16::from_le_bytes([version_b[0], version_b[1]]);
    if u64::from(version) != 1 {
        return Err(CleanRoomError::InvalidFieldConstant {
            field: "version",
            expected: 1,
            actual: u64::from(version),
        });
    }
    let flags_b = reader.read_exact(2)?;
    let flags = u16::from_le_bytes([flags_b[0], flags_b[1]]);
    let declared_total_bytes_b = reader.read_exact(4)?;
    let declared_total_bytes = u32::from_le_bytes([declared_total_bytes_b[0], declared_total_bytes_b[1], declared_total_bytes_b[2], declared_total_bytes_b[3]]);
    let chunk_count_b = reader.read_exact(4)?;
    let chunk_count = u32::from_le_bytes([chunk_count_b[0], chunk_count_b[1], chunk_count_b[2], chunk_count_b[3]]);

    let header = Header {
        version,
        flags,
        declared_total_bytes,
        chunk_count,
    };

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

    Ok(Document { header, chunks })
}

impl Document {
    /// Encodes the document deterministically into bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&self.header.version.to_le_bytes());
        out.extend_from_slice(&self.header.flags.to_le_bytes());
        out.extend_from_slice(&self.header.declared_total_bytes.to_le_bytes());
        out.extend_from_slice(&self.header.chunk_count.to_le_bytes());
        for chunk in &self.chunks {
            out.extend_from_slice(&chunk.tag);
            out.extend_from_slice(&(chunk.payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&chunk.payload);
        }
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

    fn sample_header() -> Header {
        Header {
            version: 1u16,
            flags: 1,
            declared_total_bytes: 1,
            chunk_count: 1,
        }
    }

    #[test]
    fn round_trips_clean_room_document() {
        let doc = Document {
            header: sample_header(),
            chunks: vec![Chunk { tag: *b"META", payload: b"clean-room".to_vec() }],
        };
        let encoded = doc.encode();
        let decoded = parse_bytes(&encoded).expect("round-trip parse");
        assert_eq!(decoded, doc);
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = vec![0xFF; MAGIC.len() + 16];
        bytes[0] ^= 0x55;
        let err = parse_bytes(&bytes).unwrap_err();
        assert!(matches!(err, CleanRoomError::InvalidMagic { .. }));
    }

    #[test]
    fn rejects_truncated_header() {
        let truncated = if MAGIC.len() > 1 { &MAGIC[..1] } else { &[] };
        if !MAGIC.is_empty() || !sample_header_encoded_empty() {
            assert!(parse_bytes(truncated).is_err());
        }
    }

    fn sample_header_encoded_empty() -> bool {
        let doc = Document { header: sample_header(), chunks: Vec::new() };
        doc.encode().is_empty()
    }
}
