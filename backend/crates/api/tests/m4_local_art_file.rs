//! The ready-made painting for the M4 phone run (F-03, AV 2026-12-24): `PET_LOCAL_ART_FILE`.
//! Temp files only; no network, no database. Which generator is chosen is covered in `local.rs`,
//! and the whole path from photo to painting in `m4_local_studio.rs`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use pet_api::local::ArtFile;
use pet_studio::ports::{ArtGenerator, GenError, Image, PaintRequest};
use pet_studio::templates::{SizeHint, Species, Template};
use pet_studio::testing::{jpeg_bytes, png_bytes};
use pet_studio::tweaks::Tweaks;
use pet_studio::worker::MAX_ART_BYTES;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

const UNUSABLE: GenError = GenError::Failed("local_art_unusable");

/// A folder of its own, removed at the end of the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("pet-art-file-{}", Uuid::new_v4()));
        fs::create_dir(&dir).expect("folder");
        Self(dir)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).expect("write");
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn request() -> PaintRequest {
    PaintRequest {
        photo: Image {
            bytes: jpeg_bytes(1),
            content_type: "image/jpeg",
        },
        reference_art: None,
        species: Species::Dog,
        size: Some(SizeHint::Small),
        template_candidates: Template::candidates(Species::Dog),
        tweaks: Tweaks::default(),
    }
}

fn open(path: &Path) -> ArtFile {
    ArtFile::open(path).unwrap_or_else(|e| panic!("usable file refused: {e}"))
}

/// A PNG header in a file of `len` bytes.
fn png_of_length(folder: &Folder, len: usize) -> PathBuf {
    let path = folder.file("sized.png", &png_bytes(1));
    let file = fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .expect("open");
    file.set_len(len as u64).expect("resize");
    path
}

#[tokio::test]
async fn the_painting_is_the_file_and_names_no_template() {
    let folder = Folder::new();
    // The type comes from the bytes, so a wrong extension does not matter.
    for (name, bytes, kind) in [
        ("a.png", png_bytes(3), "image/png"),
        ("b.jpg", jpeg_bytes(4), "image/jpeg"),
        ("c.png", jpeg_bytes(5), "image/jpeg"),
    ] {
        let painting = open(&folder.file(name, &bytes)).paint(&request()).await;
        let painting = painting.expect("painted");
        assert_eq!(painting.image.bytes, bytes, "{name}");
        assert_eq!(painting.image.content_type, kind, "{name}");
        assert_eq!(painting.suggested_template, None, "{name}");
    }
}

#[test]
fn an_unusable_file_is_refused_when_opened() {
    let folder = Folder::new();
    for (what, path) in [
        ("missing", folder.0.join("missing.png")),
        ("a folder", folder.0.clone()),
        ("empty", folder.file("empty.png", b"")),
        (
            "text",
            folder.file("text.png", b"<html>not an image</html>"),
        ),
        ("webp", folder.file("w.webp", b"RIFF\0\0\0\0WEBPVP8 ")),
        ("too large", png_of_length(&folder, MAX_ART_BYTES + 1)),
    ] {
        assert_eq!(ArtFile::open(&path).err(), Some(UNUSABLE), "{what}");
    }
}

#[test]
fn the_largest_allowed_file_is_accepted() {
    let folder = Folder::new();
    open(&png_of_length(&folder, MAX_ART_BYTES));
}

#[test]
fn a_relative_path_is_refused_even_when_the_file_exists() {
    // Tests run in the crate's folder; the file is made there so only the path is at fault.
    let name = format!("pet-art-{}.png", Uuid::new_v4());
    fs::write(&name, png_bytes(1)).expect("write");
    let refused = ArtFile::open(Path::new(&name)).err();
    let _ = fs::remove_file(&name);
    assert_eq!(refused, Some(UNUSABLE));
}

/// Collects log lines.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Lines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("log").extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn a_file_that_goes_bad_fails_the_painting_and_the_log_never_has_the_path() {
    let lines = Lines::default();
    let sink = lines.clone();
    let log = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || sink.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(log);

    let folder = Folder::new();
    let path = folder.file("sized.png", &png_bytes(1));
    let art = open(&path);
    fs::write(&path, b"<html>not an image</html>").expect("overwrite");
    assert_eq!(art.paint(&request()).await.err(), Some(UNUSABLE), "text");
    png_of_length(&folder, MAX_ART_BYTES + 1);
    assert_eq!(art.paint(&request()).await.err(), Some(UNUSABLE), "large");
    fs::remove_file(&path).expect("remove");
    assert_eq!(art.paint(&request()).await.err(), Some(UNUSABLE), "gone");
    // Put right, it paints again without a restart.
    folder.file("sized.png", &png_bytes(2));
    let painting = art.paint(&request()).await.expect("painted");
    assert_eq!(painting.image.bytes, png_bytes(2));

    let text = String::from_utf8(lines.0.lock().expect("log").clone()).expect("utf-8");
    assert!(
        text.contains("PET_LOCAL_ART_FILE"),
        "says what to fix: {text}"
    );
    let folder_name = folder.0.file_name().expect("name").to_string_lossy();
    assert!(!text.contains(&*folder_name), "the path was logged: {text}");
    assert!(!text.contains("sized.png"), "the path was logged: {text}");
}
