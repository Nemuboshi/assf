//! Subtitle bytes to text: BOMs first, strict UTF-8 second, then legacy
//! encoding detection with `chardetng` and `encoding_rs`.

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use thiserror::Error;

use crate::core::model::SourceEncoding;

/// Decoded subtitle text plus the encoding that produced it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedText {
    /// UTF-8 text without the byte-order mark.
    pub text: String,
    /// Encoding used for the decode.
    pub encoding: SourceEncoding,
    /// Whether a byte-order mark was present.
    pub had_bom: bool,
}

/// Failure to decode subtitle bytes.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// A UTF-16 stream had an odd number of bytes.
    #[error("UTF-16 input has an odd byte length")]
    OddUtf16Length,
    /// A UTF-16 stream contained an invalid surrogate sequence.
    #[error("UTF-16 input is not valid Unicode")]
    InvalidUtf16,
    /// The detected legacy encoding could not decode the bytes cleanly.
    #[error("bytes are not valid {encoding}")]
    Malformed {
        /// The encoding name that failed.
        encoding: &'static str,
    },
}

/// Decodes subtitle bytes.
///
/// # Errors
///
/// Returns [`DecodeError`] for malformed UTF-16 and for legacy byte streams
/// that the detected encoding cannot decode without replacement.
pub fn decode_subtitle(bytes: &[u8]) -> Result<DecodedText, DecodeError> {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        let text = std::str::from_utf8(rest)
            .map_err(|_| DecodeError::Malformed { encoding: "UTF-8" })?
            .to_owned();
        return Ok(DecodedText {
            text,
            encoding: SourceEncoding::UTF_8_BOM,
            had_bom: true,
        });
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return decode_utf16(rest, true);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return decode_utf16(rest, false);
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Ok(DecodedText {
            text: text.to_owned(),
            encoding: SourceEncoding::UTF_8,
            had_bom: false,
        });
    }

    let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
    let _ = detector.feed(bytes, true);
    let encoding: &'static encoding_rs::Encoding = detector.guess(None, Utf8Detection::Deny);
    let (decoded, _, had_errors) = encoding.decode(bytes);
    if had_errors {
        return Err(DecodeError::Malformed {
            encoding: encoding.name(),
        });
    }
    Ok(DecodedText {
        text: decoded.into_owned(),
        encoding: SourceEncoding::new(encoding.name()),
        had_bom: false,
    })
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> Result<DecodedText, DecodeError> {
    let (chunks, remainder) = bytes.as_chunks::<2>();
    if !remainder.is_empty() {
        return Err(DecodeError::OddUtf16Length);
    }
    let mut units = Vec::with_capacity(bytes.len().checked_div(2).unwrap_or_default());
    for chunk in chunks {
        let pair = *chunk;
        units.push(if little_endian {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        });
    }
    let text = String::from_utf16(&units).map_err(|_| DecodeError::InvalidUtf16)?;
    Ok(DecodedText {
        text,
        encoding: if little_endian {
            SourceEncoding::UTF_16_LE
        } else {
            SourceEncoding::UTF_16_BE
        },
        had_bom: true,
    })
}

#[cfg(test)]
mod tests {
    use super::{DecodeError, decode_subtitle};
    use crate::core::model::SourceEncoding;

    #[test]
    fn plain_utf8_is_decoded() -> Result<(), DecodeError> {
        let decoded = decode_subtitle("你好，ASSF".as_bytes())?;
        assert_eq!(decoded.text, "你好，ASSF");
        assert_eq!(decoded.encoding, SourceEncoding::UTF_8);
        assert!(!decoded.had_bom);
        Ok(())
    }

    #[test]
    fn utf8_bom_is_stripped() -> Result<(), DecodeError> {
        let bytes = [0xEF, 0xBB, 0xBF, b'A', b'B'];
        let decoded = decode_subtitle(&bytes)?;
        assert_eq!(decoded.text, "AB");
        assert_eq!(decoded.encoding, SourceEncoding::UTF_8_BOM);
        assert!(decoded.had_bom);
        Ok(())
    }

    #[test]
    fn utf16le_bom_is_decoded() -> Result<(), DecodeError> {
        let bytes = [0xFF, 0xFE, 0x60, 0x4F, 0x7D, 0x59];
        let decoded = decode_subtitle(&bytes)?;
        assert_eq!(decoded.text, "你好");
        assert_eq!(decoded.encoding, SourceEncoding::UTF_16_LE);
        Ok(())
    }

    #[test]
    fn invalid_utf16_surrogate_is_an_error() {
        let bytes = [0xFF, 0xFE, 0x00, 0xD8];
        assert_eq!(decode_subtitle(&bytes), Err(DecodeError::InvalidUtf16));
    }

    #[test]
    fn odd_utf16_is_an_error() {
        let bytes = [0xFF, 0xFE, 0x00];
        assert_eq!(decode_subtitle(&bytes), Err(DecodeError::OddUtf16Length));
    }

    #[test]
    fn gbk_bytes_are_detected() -> Result<(), DecodeError> {
        let bytes = [0xC4, 0xE3, 0xBA, 0xC3, 0xA3, 0xAC, 0xCA, 0xC0, 0xBD, 0xE7];
        let decoded = decode_subtitle(&bytes)?;
        assert_eq!(decoded.text, "你好，世界");
        Ok(())
    }

    #[test]
    fn empty_input_is_utf8() -> Result<(), DecodeError> {
        let decoded = decode_subtitle(&[])?;
        assert_eq!(decoded.text, "");
        assert_eq!(decoded.encoding, SourceEncoding::UTF_8);
        Ok(())
    }
}
