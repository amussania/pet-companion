//! Image checks from the bytes themselves (QC brief s5: magic bytes, not just the extension).
//! Used for owner photos, the generator's output and an artist's fixed painting.

/// An image type the studio accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageType {
    /// JPEG.
    Jpeg,
    /// PNG.
    Png,
    /// WebP.
    Webp,
}

impl ImageType {
    /// The MIME type stored and sent for this image.
    pub fn mime(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }

    /// Parses a declared MIME type (`Content-Type`), ignoring parameters and case.
    pub fn from_mime(raw: &str) -> Option<Self> {
        let base = raw.split(';').next().unwrap_or_default().trim();
        match base.to_ascii_lowercase().as_str() {
            "image/jpeg" | "image/jpg" => Some(Self::Jpeg),
            "image/png" => Some(Self::Png),
            "image/webp" => Some(Self::Webp),
            _ => None,
        }
    }
}

/// Reads the image type from the first bytes. `None` for anything that is not JPEG, PNG or WebP.
pub fn sniff(bytes: &[u8]) -> Option<ImageType> {
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
    if bytes.len() >= 8 && bytes.starts_with(PNG) {
        return Some(ImageType::Png);
    }
    if bytes.len() >= 4 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some(ImageType::Jpeg);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(ImageType::Webp);
    }
    None
}

/// Why an image was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageRejection {
    /// Empty or over the limit.
    Size,
    /// Not an accepted type, or the bytes disagree with the declared type.
    Type,
}

/// Checks `bytes` against `max_bytes` and, when given, the declared MIME type. Returns the type
/// read from the bytes.
pub fn check(
    bytes: &[u8],
    declared: Option<&str>,
    max_bytes: usize,
) -> Result<ImageType, ImageRejection> {
    if bytes.is_empty() || bytes.len() > max_bytes {
        return Err(ImageRejection::Size);
    }
    let found = sniff(bytes).ok_or(ImageRejection::Type)?;
    if let Some(declared) = declared
        && ImageType::from_mime(declared) != Some(found)
    {
        return Err(ImageRejection::Type);
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png() -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
        v.extend_from_slice(&[0; 16]);
        v
    }

    #[test]
    fn types_are_read_from_magic_bytes() {
        assert_eq!(sniff(&png()), Some(ImageType::Png));
        assert_eq!(
            sniff(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0]),
            Some(ImageType::Jpeg)
        );
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some(ImageType::Webp));
        assert_eq!(sniff(b"GIF89a......"), None);
        assert_eq!(sniff(b"<svg xmlns="), None);
        assert_eq!(sniff(b"%PDF-1.7"), None);
        assert_eq!(sniff(&[]), None);
    }

    #[test]
    fn declared_type_must_match_the_bytes() {
        assert_eq!(check(&png(), Some("image/png"), 100), Ok(ImageType::Png));
        assert_eq!(
            check(&png(), Some("IMAGE/PNG; charset=binary"), 100),
            Ok(ImageType::Png)
        );
        assert_eq!(
            check(&png(), Some("image/jpeg"), 100),
            Err(ImageRejection::Type)
        );
        assert_eq!(
            check(&png(), Some("text/html"), 100),
            Err(ImageRejection::Type)
        );
        assert_eq!(check(&png(), None, 100), Ok(ImageType::Png));
    }

    #[test]
    fn size_is_bounded_both_ways() {
        assert_eq!(check(&[], None, 100), Err(ImageRejection::Size));
        assert_eq!(check(&png(), None, 10), Err(ImageRejection::Size));
        assert_eq!(check(&png(), None, png().len()), Ok(ImageType::Png));
    }
}
