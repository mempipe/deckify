use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

fn fixture(name: &str) -> String {
    format!(
        "{}/../../fixtures/generated/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

/// A path for this test alone, removed first.
fn scratch(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("deckify-cli-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

fn deckify(args: &[&str], stdin: Option<&str>) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_deckify"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    pipe.write_all(stdin.unwrap_or_default().as_bytes())
        .unwrap();
    drop(pipe);
    child.wait_with_output().unwrap()
}

fn json_of(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(bytes)))
}

#[test]
fn inspect_prints_the_deck_as_json() {
    let output = deckify(&["inspect", &fixture("basic.pptx")], None);
    assert!(output.status.success());
    let deck = json_of(&output.stdout);
    assert_eq!(deck["format"], "deckify-engine.inspect/1");
    assert_eq!(deck["slides"][1]["id"], "slide:257");
    assert_eq!(deck["slides"][1]["shapes"][0]["support"], "editable");
    assert_eq!(deck["slides"][1]["shapes"][8]["support"], "opaque");
    // A frame says which of its halves no command can set, and only then.
    let table = &deck["slides"][1]["shapes"][6]["frame"];
    assert_eq!(deck["slides"][1]["shapes"][6]["kind"], "table");
    assert!(table.get("move_locked").is_none());
    assert_eq!(
        table["resize_locked"],
        "a table's size comes from its columns and rows, which the engine does not edit yet"
    );
    assert!(
        deck["slides"][1]["shapes"][2]["frame"]
            .get("resize_locked")
            .is_none()
    );
    assert_eq!(
        deck["layouts"][0]["shapes"][0]["reason"],
        "layouts and masters are not editable"
    );
}

#[test]
fn apply_writes_the_edited_deck_and_names_what_was_made_in_it() {
    let out = scratch("applied.pptx");
    let commands = scratch("commands.json");
    let batch = json!([
        {"type": "add_slide", "layout": "layout:2", "after": "slide:256"},
        {"type": "split_paragraph", "at": {"paragraph": "slide:258/shape:1/p:0", "offset": 5}},
        {"type": "move_shape", "shape": "slide:257/shape:3", "x": 1, "y": 2},
    ]);
    std::fs::write(&commands, batch.to_string()).unwrap();
    let args = [
        "apply",
        &fixture("basic.pptx"),
        commands.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ];
    let output = deckify(&args, None);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    // The new slide is named as the written file names it.
    assert_eq!(
        json_of(&output.stdout),
        json!({"applied": 3, "made": ["slide:259", "slide:258/shape:1/p:1", null]})
    );

    let inspected = json_of(&deckify(&["inspect", out.to_str().unwrap()], None).stdout);
    let ids: Vec<_> = inspected["slides"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].clone())
        .collect();
    assert_eq!(ids, ["slide:256", "slide:259", "slide:257", "slide:258"]);
    let validated = deckify(&["validate", out.to_str().unwrap()], None);
    assert!(validated.status.success());
    assert_eq!(json_of(&validated.stdout)["valid"], true);
}

#[test]
fn a_batch_fills_the_slide_it_adds_and_names_paragraphs_as_they_end_up() {
    let out = scratch("batch.pptx");
    let split = |offset: usize| json!({"type": "split_paragraph", "at": {"paragraph": "slide:258/shape:1/p:0", "offset": offset}});
    let batch = json!([
        split(5),
        {"type": "add_slide", "layout": "layout:2", "after": "slide:258"},
        {"type": "insert_text", "at": {"paragraph": "slide:1.0.0/shape:1/p:0", "offset": 0}, "text": "Added"},
        split(2),
    ]);
    let args = [
        "apply",
        &fixture("basic.pptx"),
        "-",
        "--out",
        out.to_str().unwrap(),
    ];
    let output = deckify(&args, Some(&batch.to_string()));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        json_of(&output.stdout)["made"],
        json!([
            "slide:258/shape:1/p:2",
            "slide:259",
            null,
            "slide:258/shape:1/p:1"
        ])
    );

    let inspected = json_of(&deckify(&["inspect", out.to_str().unwrap()], None).stdout);
    let paragraph = |slide: usize, n: usize| {
        inspected["slides"][slide]["shapes"][0]["text"]["paragraphs"][n]["text"].clone()
    };
    assert_eq!(inspected["slides"][3]["id"], "slide:259");
    assert_eq!(paragraph(3, 0), "Added");
    assert_eq!(
        [paragraph(2, 0), paragraph(2, 1), paragraph(2, 2)],
        ["Th", "ird", " slide"]
    );
}

#[test]
fn apply_reads_commands_from_standard_input() {
    let out = scratch("stdin.pptx");
    let batch = json!([{"type": "delete_slide", "slide": "slide:258"}]).to_string();
    let args = [
        "apply",
        &fixture("basic.pptx"),
        "-",
        "--out",
        out.to_str().unwrap(),
    ];
    let output = deckify(&args, Some(&batch));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let inspected = json_of(&deckify(&["inspect", out.to_str().unwrap()], None).stdout);
    assert_eq!(inspected["slides"].as_array().unwrap().len(), 2);
}

#[test]
fn a_refused_batch_says_why_and_writes_nothing() {
    let out = scratch("refused.pptx");
    let batch = json!([
        {"type": "move_shape", "shape": "slide:257/shape:3", "x": 1, "y": 2},
        {"type": "delete_slide", "slide": "slide:300"},
    ])
    .to_string();
    let args = [
        "apply",
        &fixture("basic.pptx"),
        "-",
        "--out",
        out.to_str().unwrap(),
    ];
    let output = deckify(&args, Some(&batch));
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        json_of(&output.stderr),
        json!({"error": {
            "command": 1,
            "code": "unknown_node",
            "node": "slide:300",
            "message": "command 1 was refused: no node slide:300 in the deck as it reads now",
        }})
    );
    assert!(!out.exists());
}

#[test]
fn what_cannot_be_read_fails_with_a_code() {
    let code = |args: &[&str], stdin: Option<&str>| {
        let output = deckify(args, stdin);
        assert_eq!(output.status.code(), Some(1));
        json_of(&output.stderr)["error"]["code"].clone()
    };
    let out = scratch("unwritten.pptx");
    let out = out.to_str().unwrap();
    assert_eq!(code(&[], None), "usage");
    assert_eq!(code(&["inspect"], None), "usage");
    assert_eq!(code(&["inspect", "no-such-deck.pptx"], None), "io");
    assert_eq!(
        code(
            &[
                "inspect",
                &format!("{}/Cargo.toml", env!("CARGO_MANIFEST_DIR"))
            ],
            None
        ),
        "unreadable_deck"
    );
    assert_eq!(
        code(
            &["apply", &fixture("basic.pptx"), "-", "--out", out],
            Some("not json")
        ),
        "invalid_commands"
    );
    assert_eq!(
        code(
            &["apply", &fixture("basic.pptx"), "-", "--out", out],
            Some(r#"[{"type": "paint"}]"#)
        ),
        "invalid_commands"
    );
    assert!(!std::path::Path::new(out).exists());

    let invalid = deckify(
        &[
            "validate",
            &format!("{}/Cargo.toml", env!("CARGO_MANIFEST_DIR")),
        ],
        None,
    );
    assert_eq!(invalid.status.code(), Some(1));
    assert_eq!(json_of(&invalid.stdout)["valid"], false);
    assert_eq!(json_of(&invalid.stderr)["error"]["code"], "invalid_package");
}

#[test]
fn render_draws_each_slide_to_its_own_file() {
    let out = scratch("render");
    let _ = std::fs::remove_dir_all(&out);
    let output = deckify(
        &[
            "render",
            &fixture("basic.pptx"),
            "--out",
            out.to_str().unwrap(),
        ],
        None,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rendered = json_of(&output.stdout);
    assert_eq!(
        rendered,
        json!({"slides": [
            {"id": "slide:256", "file": "slide-1.svg"},
            {"id": "slide:257", "file": "slide-2.svg"},
            {"id": "slide:258", "file": "slide-3.svg"},
        ]})
    );
    let page = std::fs::read_to_string(out.join("slide-2.svg")).unwrap();
    assert!(page.starts_with("<svg ") && page.contains("Second slide"));
    std::fs::remove_dir_all(&out).unwrap();
}

#[test]
fn the_schema_covers_every_command_and_the_inspection() {
    let output = deckify(&["schema"], None);
    assert!(output.status.success());
    let schema = json_of(&output.stdout);
    let text = schema.to_string();
    for command in [
        "insert_text",
        "delete_text",
        "split_paragraph",
        "join_paragraphs",
        "move_shape",
        "resize_shape",
        "add_slide",
        "delete_slide",
        "move_slide",
    ] {
        assert!(
            text.contains(&format!(r#""const":"{command}""#)),
            "{command} is not in the schema"
        );
    }
    for code in [
        "unknown_node",
        "wrong_kind",
        "read_only",
        "range",
        "invalid_text",
        "refused",
    ] {
        assert!(
            text.contains(&format!(r#""const":"{code}""#)),
            "{code} is not in the schema"
        );
    }
    let properties = &schema["properties"];
    for name in [
        "commands",
        "inspection",
        "applied",
        "validation",
        "rendered",
        "refusal",
    ] {
        assert!(
            properties.get(name).is_some(),
            "{name} is not in the schema"
        );
    }
    // The schema describes what the inspection holds, and nothing the
    // engine keeps to itself.
    let shape = &schema["$defs"]["Shape"]["properties"];
    assert!(shape.get("frame").is_some() && shape.get("support").is_some());
    assert!(shape.get("child_space").is_some());
    let frame = &schema["$defs"]["Frame"]["properties"];
    assert!(frame.get("move_locked").is_some() && frame.get("resize_locked").is_some());
    assert!(
        schema["$defs"]["Paragraph"]["properties"]
            .get("span")
            .is_none()
    );
}

#[test]
fn notices_prints_the_third_party_notices_the_binary_carries() {
    let out = deckify(&["notices"], None);
    assert!(out.status.success());
    let notices = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/NOTICES.md")).unwrap();
    assert_eq!(out.stdout, notices);
}

#[test]
fn the_schema_does_not_require_a_field_the_inspection_leaves_out() {
    let out = deckify(&["schema"], None);
    assert!(out.status.success());
    let schema = json_of(&out.stdout);
    // Each is left out when it is empty or false.
    for (definition, field) in [
        ("Deck", "held"),
        ("Frame", "inherited"),
        ("Shape", "children"),
        ("Inline", "text"),
    ] {
        let required = &schema["$defs"][definition]["required"];
        assert!(
            !required.as_array().unwrap().iter().any(|f| f == field),
            "{definition}.{field} is required: {required}"
        );
    }
}
