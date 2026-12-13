#[path = "common/notices.rs"]
mod notices;

#[test]
fn the_checked_in_notices_are_what_the_generator_writes() {
    let path = notices::root().join("crates/deckify-cli/NOTICES.md");
    let checked_in = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        checked_in == notices::generate(),
        "NOTICES.md differs: run `cargo run -p deckify-cli --example make_notices`"
    );
}

#[test]
fn every_file_the_crates_embed_has_a_notice() {
    let root = notices::root();
    let mut embedded = Vec::new();
    for krate in [
        "deckify-engine",
        "deckify-engine-yrs",
        "deckify-engine-wasm",
        "deckify-cli",
    ] {
        let src = root.join("crates").join(krate).join("src");
        for entry in std::fs::read_dir(&src).unwrap() {
            let path = entry.unwrap().path();
            let text = std::fs::read_to_string(&path).unwrap();
            for (at, _) in text.match_indices("include_") {
                let rest = &text[at..];
                let Some(arg) = rest
                    .strip_prefix("include_str!(\"")
                    .or_else(|| rest.strip_prefix("include_bytes!(\""))
                else {
                    continue;
                };
                let target = &arg[..arg.find('"').unwrap()];
                let file = src.join(target).canonicalize().unwrap();
                embedded.push(
                    file.strip_prefix(root.canonicalize().unwrap())
                        .unwrap()
                        .to_path_buf(),
                );
            }
        }
    }
    assert!(!embedded.is_empty());
    for file in embedded {
        let file = file.to_string_lossy();
        let noticed = notices::EMBEDDED.iter().any(|(listed, _)| *listed == file);
        assert!(
            noticed || file == "crates/deckify-cli/NOTICES.md",
            "{file} is embedded without a notice: list it in tests/common/notices.rs"
        );
    }
}
