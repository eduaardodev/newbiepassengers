//! Editing OMSI text files without changing their encoding.

use encoding_rs::{Encoding, UTF_16BE, UTF_16LE, UTF_8, WINDOWS_1252};

#[derive(Debug, Clone, Copy)]
pub struct Format {
    encoding: &'static Encoding,
    bom: &'static [u8],
}

pub fn decode(bytes: &[u8]) -> (String, Format) {
    let (encoding, bom_len) = Encoding::for_bom(bytes).unwrap_or((WINDOWS_1252, 0));
    let (text, _) = encoding.decode_without_bom_handling(&bytes[bom_len..]);
    let bom: &'static [u8] = match bom_len {
        0 => &[],
        _ if encoding == UTF_8 => &[0xEF, 0xBB, 0xBF],
        _ if encoding == UTF_16LE => &[0xFF, 0xFE],
        _ => &[0xFE, 0xFF],
    };
    (text.into_owned(), Format { encoding, bom })
}

pub fn encode(text: &str, format: Format) -> Vec<u8> {
    let mut out = format.bom.to_vec();
    // `encoding_rs` only decodes UTF-16, so it is encoded by hand.
    if format.encoding == UTF_16LE {
        out.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    } else if format.encoding == UTF_16BE {
        out.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
    } else {
        out.extend_from_slice(&format.encoding.encode(text).0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_byte_survives_a_round_trip() {
        let all: Vec<u8> = (0..=255).collect();
        let utf16 = [0xFF, 0xFE, b'a', 0, 0xE9, 0];
        for bytes in [&all[..], &utf16[..], b"\xEF\xBB\xBFx\r\n"] {
            let (text, format) = decode(bytes);
            assert_eq!(encode(&text, format), bytes);
        }
    }
}
