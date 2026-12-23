//! Tests for the local media store, on real files in the system's temporary folder.

use super::*;
use crate::keys;
use time::macros::datetime;

/// A clock the test moves by hand.
struct HandClock(Mutex<OffsetDateTime>);
impl HandClock {
    fn advance(&self, by: Duration) {
        *self.0.lock().expect("clock") += by;
    }
}
impl Clock for HandClock {
    fn now(&self) -> OffsetDateTime {
        *self.0.lock().expect("clock")
    }
}

/// A store in its own folder under the system's temporary folder, removed afterwards.
struct Fixture {
    dir: PathBuf,
    clock: Arc<HandClock>,
    media: LocalMedia,
}
impl Fixture {
    fn new(base: Option<&str>) -> Self {
        let dir = std::env::temp_dir().join(format!("pet-local-media-{}", Uuid::new_v4()));
        let clock = Arc::new(HandClock(Mutex::new(datetime!(2026-12-23 06:30 UTC))));
        let media = LocalMedia::open(&dir, base, clock.clone()).expect("open");
        Self { dir, clock, media }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

const BASE: &str = "https://pet.example/";
const TTL: Duration = Duration::minutes(10);

fn token_of(url: &str) -> String {
    url.strip_prefix("https://pet.example/v1/local/media/")
        .expect("the link starts with the public address")
        .to_owned()
}

fn files_under(dir: &Path) -> usize {
    fs::read_dir(dir).map_or(0, |entries| {
        entries
            .map(|e| e.expect("entry").path())
            .map(|p| if p.is_dir() { files_under(&p) } else { 1 })
            .sum()
    })
}

#[tokio::test]
async fn bytes_and_type_come_back_and_delete_leaves_no_file() {
    let f = Fixture::new(Some(BASE));
    let key = keys::photo(Uuid::new_v4());
    f.media
        .put(&key, vec![1, 2, 3], "image/webp")
        .await
        .expect("put");
    assert_eq!(f.media.get(&key).await, Ok(vec![1, 2, 3]));
    let url = f.media.signed_url(&key, TTL).expect("link");
    let image = f.media.open_link(&token_of(&url)).await.expect("image");
    assert_eq!(image.content_type, "image/webp");

    f.media.delete(&key).await.expect("delete");
    assert!(f.media.get(&key).await.is_err());
    assert_eq!(files_under(&f.dir), 0, "bytes and type are both gone");
    assert!(f.media.open_link(&token_of(&url)).await.is_none());
    f.media.delete(&key).await.expect("deleting again is fine");
}

#[tokio::test]
async fn keys_outside_an_account_are_refused_everywhere() {
    let f = Fixture::new(Some(BASE));
    for bad in [
        "",
        "accounts",
        "accounts/",
        "accounts/a",
        "other/a/b",
        "/accounts/a/b",
        "accounts/../x/y",
        "accounts/a/..",
        "accounts/a/b..c",
        "accounts/a/./b",
        "accounts/a//b",
        "accounts/a\\..\\b/c",
        "accounts/a/b:stream",
        "accounts/a/b.type",
    ] {
        assert!(
            f.media.put(bad, vec![1], "image/png").await.is_err(),
            "put {bad:?}"
        );
        assert!(f.media.get(bad).await.is_err(), "get {bad:?}");
        assert!(f.media.delete(bad).await.is_err(), "delete {bad:?}");
        assert!(f.media.signed_url(bad, TTL).is_err(), "link {bad:?}");
    }
    assert_eq!(files_under(&f.dir), 0);
    // The refusals are about the keys, not a store that refuses everything.
    f.media
        .put("accounts/a/b", vec![1], "image/png")
        .await
        .expect("a good key");
}

#[tokio::test]
async fn deleting_an_account_removes_all_its_files_and_no_one_elses() {
    let f = Fixture::new(Some(BASE));
    let (gone, stays) = (Uuid::new_v4(), Uuid::new_v4());
    for key in [keys::photo(gone), keys::photo(gone), keys::art(gone)] {
        f.media.put(&key, vec![1], "image/png").await.expect("put");
    }
    let kept = keys::photo(stays);
    f.media.put(&kept, vec![2], "image/png").await.expect("put");

    f.media.delete_account_objects(gone).await.expect("sweep");
    assert!(!f.dir.join("accounts").join(gone.to_string()).exists());
    assert_eq!(f.media.get(&kept).await, Ok(vec![2]));
    f.media
        .delete_account_objects(gone)
        .await
        .expect("an empty prefix is fine");
}

#[tokio::test]
async fn a_link_works_until_its_lifetime_ends() {
    let f = Fixture::new(Some(BASE));
    let key = keys::art(Uuid::new_v4());
    f.media.put(&key, vec![7], "image/png").await.expect("put");
    let token = token_of(&f.media.signed_url(&key, TTL).expect("link"));
    assert_eq!(
        f.media.open_link(&token).await.expect("fresh").bytes,
        vec![7]
    );
    assert!(f.media.open_link("unknown").await.is_none());
    assert!(f.media.open_link("").await.is_none());
    f.clock.advance(TTL - Duration::SECOND);
    assert!(f.media.open_link(&token).await.is_some());
    f.clock.advance(Duration::SECOND);
    assert!(f.media.open_link(&token).await.is_none(), "expired");

    // Expired links are dropped when a new one is made, so polling cannot grow memory for ever.
    f.media.signed_url(&key, TTL).expect("link");
    assert_eq!(f.media.links().len(), 1);
}

#[tokio::test]
async fn tokens_are_long_random_and_say_nothing_about_the_object() {
    let f = Fixture::new(Some(BASE));
    let key = keys::art(Uuid::new_v4());
    let a = f.media.signed_url(&key, TTL).expect("link");
    let b = f.media.signed_url(&key, TTL).expect("link");
    assert_ne!(a, b);
    let raw = URL_SAFE_NO_PAD.decode(token_of(&a)).expect("base64url");
    assert_eq!(raw.len(), 32, "256 bits");
    assert!(!a.contains("accounts"));
}

#[tokio::test]
async fn no_link_without_an_https_address() {
    for base in [
        None,
        Some(""),
        Some("http://pet.example"),
        Some("HTTPS://pet.example"),
        Some("https://"),
        Some("https:///path"),
        Some("https://pet.example?x=1"),
        Some("https://pet.example/#x"),
        Some("https://user@pet.example"),
        Some("https://pet example"),
    ] {
        let f = Fixture::new(base);
        assert!(!f.media.can_link(), "{base:?}");
        assert_eq!(
            f.media.signed_url(&keys::art(Uuid::new_v4()), TTL),
            Err(PortError::NotConfigured),
            "{base:?}"
        );
    }
    assert!(Fixture::new(Some("https://pet.example")).media.can_link());
}

// Creating a symlink needs a privilege on Windows; the Linux backend CI job runs this.
#[cfg(unix)]
#[tokio::test]
async fn symlinks_are_never_followed() {
    use std::os::unix::fs::symlink;
    let f = Fixture::new(Some(BASE));
    let outside = Fixture::new(None);
    fs::write(outside.dir.join("secret"), b"secret").expect("write");
    let account = Uuid::new_v4();
    fs::create_dir_all(f.dir.join("accounts/a")).expect("dirs");

    // A linked file.
    symlink(outside.dir.join("secret"), f.dir.join("accounts/a/file")).expect("link");
    assert!(f.media.get("accounts/a/file").await.is_err());
    // A linked content type next to a real file.
    let key = "accounts/a/typed";
    f.media.put(key, vec![1], "image/png").await.expect("put");
    let token = token_of(&f.media.signed_url(key, TTL).expect("link"));
    fs::write(outside.dir.join("kind"), "image/png").expect("write");
    fs::remove_file(f.dir.join("accounts/a/typed.type")).expect("remove");
    symlink(
        outside.dir.join("kind"),
        f.dir.join("accounts/a/typed.type"),
    )
    .expect("link");
    assert!(f.media.open_link(&token).await.is_none());
    // A linked folder, as a parent and as the whole account.
    symlink(&outside.dir, f.dir.join("accounts/a/dir")).expect("link");
    symlink(
        &outside.dir,
        f.dir.join("accounts").join(account.to_string()),
    )
    .expect("link");
    assert!(f.media.get("accounts/a/dir/secret").await.is_err());
    assert!(
        f.media
            .put("accounts/a/dir/new", vec![1], "image/png")
            .await
            .is_err()
    );
    assert!(f.media.delete("accounts/a/dir/secret").await.is_err());
    assert!(f.media.delete_account_objects(account).await.is_err());
    assert_eq!(
        fs::read(outside.dir.join("secret")).expect("untouched"),
        b"secret"
    );
    assert!(!outside.dir.join("new").exists());
}

// A junction is the folder link Windows lets anyone make; the phone run happens on Windows.
#[cfg(windows)]
#[tokio::test]
async fn junctions_are_never_followed() {
    let f = Fixture::new(Some(BASE));
    let outside = Fixture::new(None);
    fs::write(outside.dir.join("secret"), b"secret").expect("write");
    let account = Uuid::new_v4();
    fs::create_dir_all(f.dir.join("accounts")).expect("dirs");
    let link = f.dir.join("accounts").join(account.to_string());
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([&link, &outside.dir])
        .output()
        .expect("mklink");
    assert!(made.status.success(), "{made:?}");
    assert!(link.join("secret").exists(), "the junction works");

    let (secret, new) = (
        format!("accounts/{account}/secret"),
        format!("accounts/{account}/new"),
    );
    assert!(f.media.get(&secret).await.is_err());
    assert!(f.media.put(&new, vec![1], "image/png").await.is_err());
    assert!(f.media.delete(&secret).await.is_err());
    assert!(f.media.delete_account_objects(account).await.is_err());
    assert_eq!(files_under(&outside.dir), 1, "nothing added or removed");
}
