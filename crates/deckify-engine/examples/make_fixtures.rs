//! Writes the generated fixture decks to `fixtures/generated/`.
//!
//!     cargo run -p deckify-engine --example make_fixtures

#[path = "../tests/common/fixtures.rs"]
mod fixtures;

fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/generated");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, bytes) in fixtures::all() {
        std::fs::write(dir.join(name), bytes).unwrap();
        println!("{name}");
    }
}
