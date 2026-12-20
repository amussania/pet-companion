//! Windows companion app shell (CLAUDE.md section 3). M0 only: prints the line the shared
//! core returns, proving the core links on Windows. The transparent roaming window, tray,
//! voice wake and typing reaction arrive in M6. No pet logic lives in this shell.

fn main() {
    println!("{}", greeting());
}

/// The line this shell shows, taken unchanged from the shared core.
fn greeting() -> String {
    pet_ffi::hello_pet()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_shows_the_core_line_unchanged() {
        assert_eq!(greeting(), pet_ffi::hello_pet());
    }
}
