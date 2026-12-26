//! Rebuilds this crate when a migration is added, so the embedded list is never out of date.

fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
