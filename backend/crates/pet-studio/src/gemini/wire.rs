//! The Gemini `generateContent` wire format, as pure functions (no network, tested on fixtures).
//!
//! Request (Google's API reference, checked 2026-12-22): `contents[].parts[]` with a text part
//! and `inlineData { mimeType, data (base64) }` image parts; `generationConfig.responseModalities`
//! `["TEXT", "IMAGE"]` and `generationConfig.imageConfig { aspectRatio, imageSize }` with
//! `imageSize` `"1K"`. Response: `candidates[].content.parts[]` holding `inlineData` image parts
//! and `text` parts; `promptFeedback.blockReason` when the prompt was blocked;
//! `candidates[].finishReason` (for example `IMAGE_SAFETY`, `NO_IMAGE`).
//!
// QC-NOTE: Google's image-generation guide now shows its newer Interactions API; this adapter uses
// generateContent, whose reference documents every field used here but shows no image-generation
// example. The adapter has never run against the live API (no key on this machine, by design).
// The first staging run with AV's key should confirm the response shape before launch.
//
// The prompt is built only from fixed text and fixed choices (species, size, template ids, tweak
// phrases). Nothing the owner typed reaches it.

use super::IMAGE_SIZE;
use crate::images;
use crate::ports::{GenError, Image, PaintRequest, Painting};
use crate::templates::{SizeHint, Species};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};

/// The line prefix the model is asked to use for its template choice.
const TEMPLATE_PREFIX: &str = "TEMPLATE:";

/// The prompt text for a painting request.
pub fn prompt(req: &PaintRequest) -> String {
    let species = match req.species {
        Species::Dog => "dog",
        Species::Cat => "cat",
    };
    let size = match req.size {
        Some(SizeHint::Small) => " The owner says it is a small breed.",
        Some(SizeHint::Medium) => " The owner says it is a medium-sized breed.",
        Some(SizeHint::Large) => " The owner says it is a large breed.",
        None => "",
    };
    let mut text = format!(
        "Paint the {species} in the first image as a warm, friendly illustrated character for a \
         companion app: soft painterly style, full body, standing, facing the viewer, on a plain \
         light background, no text, no people, no other animals. Keep its coat colours, markings, \
         eye colour and ear shape true to the photo.{size}"
    );
    if req.reference_art.is_some() {
        text.push_str(
            " The second image is an earlier painting of this pet; keep its style and change \
             only what is listed below.",
        );
    }
    let phrases = req.tweaks.prompt_phrases();
    if !phrases.is_empty() {
        text.push_str(" Make sure that: ");
        text.push_str(&phrases.join("; "));
        text.push('.');
    }
    let ids: Vec<&str> = req.template_candidates.iter().map(|t| t.id()).collect();
    text.push_str(&format!(
        " Also reply with one line of text, {TEMPLATE_PREFIX} followed by the body shape that best \
         fits this pet, chosen from: {}.",
        ids.join(", ")
    ));
    text
}

fn inline(image: &Image) -> Value {
    json!({ "inlineData": { "mimeType": image.content_type, "data": STANDARD.encode(&image.bytes) } })
}

/// The JSON body for `models/{model}:generateContent`.
pub fn request_body(req: &PaintRequest) -> Value {
    let mut parts = vec![json!({ "text": prompt(req) }), inline(&req.photo)];
    if let Some(reference) = &req.reference_art {
        parts.push(inline(reference));
    }
    json!({
        "contents": [{ "role": "user", "parts": parts }],
        "generationConfig": {
            "responseModalities": ["TEXT", "IMAGE"],
            "imageConfig": { "aspectRatio": "1:1", "imageSize": IMAGE_SIZE }
        }
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Response {
    #[serde(default)]
    candidates: Vec<Candidate>,
    #[serde(default, alias = "prompt_feedback")]
    prompt_feedback: Option<PromptFeedback>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PromptFeedback {
    #[serde(default, alias = "block_reason")]
    block_reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    #[serde(default)]
    content: Option<Content>,
    #[serde(default, alias = "finish_reason")]
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Content {
    #[serde(default)]
    parts: Vec<Part>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Part {
    #[serde(default)]
    text: Option<String>,
    #[serde(default, alias = "inline_data")]
    inline_data: Option<InlineData>,
}

#[derive(Deserialize)]
struct InlineData {
    #[serde(default)]
    data: String,
}

/// Finish reasons that mean the provider's safety or policy filters declined.
const REFUSALS: &[&str] = &[
    "SAFETY",
    "IMAGE_SAFETY",
    "PROHIBITED_CONTENT",
    "IMAGE_PROHIBITED_CONTENT",
    "BLOCKLIST",
    "SPII",
    "RECITATION",
    "IMAGE_RECITATION",
];

/// Reads a `generateContent` response body. The image type is read from the decoded bytes,
/// not from the provider's label. Errors are fixed values and never quote the body.
pub fn parse_response(body: &[u8], max_image_bytes: usize) -> Result<Painting, GenError> {
    let r: Response =
        serde_json::from_slice(body).map_err(|_| GenError::Failed("unreadable_response"))?;
    if r.prompt_feedback.and_then(|f| f.block_reason).is_some() {
        return Err(GenError::Refused);
    }
    let Some(candidate) = r.candidates.into_iter().next() else {
        return Err(GenError::Failed("no_candidates"));
    };
    let parts = candidate.content.map(|c| c.parts).unwrap_or_default();
    let mut image = None;
    let mut suggested = None;
    for part in parts {
        if let (None, Some(data)) = (&image, part.inline_data) {
            // Base64 is 4/3 the size of the bytes; refuse before decoding anything huge.
            if data.data.len() / 4 * 3 > max_image_bytes {
                return Err(GenError::Failed("image_too_large"));
            }
            let bytes = STANDARD
                .decode(data.data.as_bytes())
                .map_err(|_| GenError::Failed("bad_image_encoding"))?;
            let kind = images::check(&bytes, None, max_image_bytes)
                .map_err(|_| GenError::Failed("bad_image"))?;
            image = Some(Image {
                bytes,
                content_type: kind.mime(),
            });
        } else if let Some(text) = part.text
            && suggested.is_none()
        {
            suggested = template_line(&text);
        }
    }
    match image {
        Some(image) => Ok(Painting {
            image,
            suggested_template: suggested,
        }),
        None => match candidate.finish_reason.as_deref() {
            Some(reason) if REFUSALS.contains(&reason) => Err(GenError::Refused),
            _ => Err(GenError::Failed("no_image")),
        },
    }
}

/// The template id from a `TEMPLATE: id` line, at most 32 characters of `[a-z_]`. The caller
/// still checks it against the offered candidates.
fn template_line(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let rest = line.trim().strip_prefix(TEMPLATE_PREFIX)?;
        let id = rest
            .trim()
            .trim_matches(|c: char| c == '.' || c == '`' || c == '*');
        (!id.is_empty()
            && id.len() <= 32
            && id.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'))
        .then(|| id.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::templates::Template;
    use crate::tweaks::{Ears, Tweaks};

    fn png() -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
        v.extend_from_slice(&[7; 32]);
        v
    }

    fn request(reference: bool) -> PaintRequest {
        PaintRequest {
            photo: Image {
                bytes: vec![0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3],
                content_type: "image/jpeg",
            },
            reference_art: reference.then(|| Image {
                bytes: png(),
                content_type: "image/png",
            }),
            species: Species::Dog,
            size: Some(SizeHint::Large),
            template_candidates: Template::candidates(Species::Dog),
            tweaks: Tweaks {
                ears: Some(Ears::Floppy),
                ..Tweaks::default()
            },
        }
    }

    #[test]
    fn the_request_asks_for_a_1k_square_image_and_text_with_the_photo_inline() {
        let body = request_body(&request(false));
        assert_eq!(body["generationConfig"]["imageConfig"]["imageSize"], "1K");
        assert_eq!(
            body["generationConfig"]["imageConfig"]["aspectRatio"],
            "1:1"
        );
        assert_eq!(
            body["generationConfig"]["responseModalities"],
            json!(["TEXT", "IMAGE"])
        );
        let parts = body["contents"][0]["parts"].as_array().expect("parts");
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[1]["inlineData"]["mimeType"], "image/jpeg");
        assert_eq!(
            parts[1]["inlineData"]["data"],
            STANDARD.encode([0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3])
        );
        let text = parts[0]["text"].as_str().expect("text");
        assert!(text.contains("dog_small, dog_medium, dog_large"));
        assert!(text.contains("the ears are floppy"));
        assert!(text.contains("large breed"));
        assert_eq!(
            request_body(&request(true))["contents"][0]["parts"]
                .as_array()
                .expect("parts")
                .len(),
            3
        );
    }

    #[test]
    fn an_image_and_template_line_are_read_from_the_response() {
        let body = json!({"candidates": [{"content": {"parts": [
            {"text": "Here you go.\nTEMPLATE: dog_large"},
            {"inlineData": {"mimeType": "image/png", "data": STANDARD.encode(png())}}
        ]}, "finishReason": "STOP"}]});
        let p = parse_response(body.to_string().as_bytes(), 1 << 20).expect("painting");
        assert_eq!(p.image.content_type, "image/png");
        assert_eq!(p.image.bytes, png());
        assert_eq!(p.suggested_template.as_deref(), Some("dog_large"));
    }

    #[test]
    fn snake_case_fields_and_a_mislabelled_image_are_handled() {
        let body = json!({"candidates": [{"content": {"parts": [
            {"inline_data": {"mime_type": "image/jpeg", "data": STANDARD.encode(png())}}
        ]}}]});
        let p = parse_response(body.to_string().as_bytes(), 1 << 20).expect("painting");
        assert_eq!(
            p.image.content_type, "image/png",
            "type read from the bytes"
        );
        assert_eq!(p.suggested_template, None);
    }

    #[test]
    fn blocks_and_missing_images_are_fixed_errors() {
        let blocked = json!({"promptFeedback": {"blockReason": "SAFETY"}});
        assert_eq!(
            parse_response(blocked.to_string().as_bytes(), 1 << 20).err(),
            Some(GenError::Refused)
        );
        let filtered = json!({"candidates": [{"finishReason": "IMAGE_SAFETY"}]});
        assert_eq!(
            parse_response(filtered.to_string().as_bytes(), 1 << 20).err(),
            Some(GenError::Refused)
        );
        let none = json!({"candidates": [{"content": {"parts": [{"text": "no"}]}, "finishReason": "NO_IMAGE"}]});
        assert_eq!(
            parse_response(none.to_string().as_bytes(), 1 << 20).err(),
            Some(GenError::Failed("no_image"))
        );
        assert_eq!(
            parse_response(b"<html>", 1 << 20).err(),
            Some(GenError::Failed("unreadable_response"))
        );
        let not_image = json!({"candidates": [{"content": {"parts": [
            {"inlineData": {"mimeType": "image/png", "data": STANDARD.encode(b"<svg></svg>")}}
        ]}}]});
        assert_eq!(
            parse_response(not_image.to_string().as_bytes(), 1 << 20).err(),
            Some(GenError::Failed("bad_image"))
        );
        let big = json!({"candidates": [{"content": {"parts": [
            {"inlineData": {"data": STANDARD.encode(vec![0u8; 4096])}}
        ]}}]});
        assert_eq!(
            parse_response(big.to_string().as_bytes(), 1024).err(),
            Some(GenError::Failed("image_too_large"))
        );
    }

    #[test]
    fn template_lines_are_strict() {
        assert_eq!(template_line("TEMPLATE: cat"), Some("cat".into()));
        assert_eq!(
            template_line("  TEMPLATE: `dog_small`."),
            Some("dog_small".into())
        );
        assert_eq!(template_line("TEMPLATE: Dog Small"), None);
        assert_eq!(template_line("TEMPLATE: ../../etc"), None);
        assert_eq!(template_line("no template here"), None);
    }
}
