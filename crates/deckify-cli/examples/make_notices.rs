//! Writes the notices `deckify notices` prints to `crates/deckify-cli/NOTICES.md`.
//!
//!     cargo run -p deckify-cli --example make_notices

#[path = "../tests/common/notices.rs"]
mod notices;

fn main() {
    let path = notices::root().join("crates/deckify-cli/NOTICES.md");
    std::fs::write(&path, notices::generate()).unwrap();
    println!("{}", path.display());
}
