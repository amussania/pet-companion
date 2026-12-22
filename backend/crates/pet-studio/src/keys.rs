//! Object keys. Every studio object lives under the owner's account prefix (so the account
//! delete's prefix sweep removes it) with a random v4 UUID name (122 random bits), so keys cannot
//! be guessed or enumerated. Keys are never returned to clients; only signed links are.

use uuid::Uuid;

/// Key for a new owner photo.
pub(crate) fn photo(account_id: Uuid) -> String {
    format!("accounts/{account_id}/studio/photos/{}", Uuid::new_v4())
}

/// Key for a new painting (the generator's or an artist's fix).
pub(crate) fn art(account_id: Uuid) -> String {
    format!("accounts/{account_id}/studio/art/{}", Uuid::new_v4())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_sit_under_the_account_prefix_and_are_unique() {
        let a = Uuid::new_v4();
        let p1 = photo(a);
        let p2 = photo(a);
        assert!(p1.starts_with(&format!("accounts/{a}/studio/photos/")));
        assert!(art(a).starts_with(&format!("accounts/{a}/studio/art/")));
        assert_ne!(p1, p2);
    }
}
