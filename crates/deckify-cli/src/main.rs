//! The deck engine's command line, for agents and scripts.
//!
//!     deckify inspect <deck>
//!     deckify apply <deck> <commands> --out <deck>
//!     deckify validate <deck>
//!     deckify render <deck> --out <directory>
//!     deckify schema
//!
//! Results are JSON on standard output. A failure is JSON on standard error,
//! with a `code` to branch on and a `message` to read, and exit status 1.

use std::io::Read;

use deckify_engine::{Command, Deck, NodeId, Refusal, ValidationReport, validate_package};
use deckify_engine_yrs::{Replica, ReplicaError};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Value, json};

const USAGE: &str = "usage: deckify inspect <deck> | apply <deck> <commands> --out <deck> | validate <deck> | render <deck> --out <directory> | schema";

/// The one replica a run edits through.
const CLIENT: u64 = 1;

/// What `apply` prints.
#[derive(Serialize, JsonSchema)]
struct Applied {
    /// How many commands were applied.
    applied: usize,
    /// What each command made, as IDs in the written deck: a new slide, or
    /// the paragraph a split started. Null for a command that made nothing,
    /// for a slide a later command deleted, and for a paragraph a later
    /// command joined to the one before it.
    made: Vec<Option<NodeId>>,
}

/// What `render` prints.
#[derive(Serialize, JsonSchema)]
struct Rendered {
    /// Each slide the deck shows, in order, with the SVG file it was drawn
    /// to.
    slides: Vec<RenderedSlide>,
}

#[derive(Serialize, JsonSchema)]
struct RenderedSlide {
    id: NodeId,
    file: String,
}

/// Everything the command line reads and writes.
#[derive(JsonSchema)]
#[allow(dead_code)]
struct Schema {
    /// What `apply` reads: a JSON array of commands. Each names nodes as the
    /// commands before it left them. Until the deck is written, the slides
    /// the batch added are `slide:1.0.0`, `slide:1.0.1` and so on, in the
    /// order it added them.
    commands: Vec<Command>,
    /// What `inspect` prints.
    inspection: Deck,
    applied: Applied,
    /// What `validate` prints.
    validation: ValidationReport,
    rendered: Rendered,
    /// The `error` of a refused `apply`, which also carries a `message`.
    refusal: Refusal,
}

struct Failure {
    code: &'static str,
    message: String,
    /// The refusal's own fields, for a refused batch.
    detail: Value,
}

fn failure(code: &'static str, message: impl ToString) -> Failure {
    Failure {
        code,
        message: message.to_string(),
        detail: json!({}),
    }
}

impl From<ReplicaError> for Failure {
    fn from(error: ReplicaError) -> Failure {
        let message = error.to_string();
        match error {
            ReplicaError::Refused(refusal) => Failure {
                code: "refused",
                message,
                detail: serde_json::to_value(&refusal).expect("a refusal is JSON"),
            },
            ReplicaError::Open(_) => failure("unreadable_deck", message),
            _ => failure("engine", message),
        }
    }
}

fn read(path: &str) -> Result<Vec<u8>, Failure> {
    std::fs::read(path).map_err(|e| failure("io", format!("{path}: {e}")))
}

fn print(value: &impl Serialize) {
    println!("{}", serde_json::to_string_pretty(value).expect("JSON"));
}

fn run(args: &[String]) -> Result<(), Failure> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["inspect", deck] => {
            let mut replica = Replica::open(CLIENT, &read(deck)?)?;
            print(&replica.deck()?);
            Ok(())
        }
        ["apply", deck, commands, "--out", out] | ["apply", "--out", out, deck, commands] => {
            let text = match *commands {
                "-" => {
                    let mut text = String::new();
                    let read = std::io::stdin().read_to_string(&mut text);
                    read.map_err(|e| failure("io", format!("standard input: {e}")))?;
                    text
                }
                path => {
                    String::from_utf8(read(path)?).map_err(|e| failure("invalid_commands", e))?
                }
            };
            let commands: Vec<Command> =
                serde_json::from_str(&text).map_err(|e| failure("invalid_commands", e))?;
            let mut replica = Replica::open(CLIENT, &read(deck)?)?;
            let made = replica.apply(&commands)?;
            let before = replica.deck()?;
            let exported = replica.export()?;

            // An export that does not validate is the engine's defect, and
            // it is not written.
            let report = validate_package(&exported);
            if !report.valid {
                return Err(Failure {
                    code: "invalid_export",
                    message:
                        "the engine wrote a package that does not validate; nothing was written"
                            .to_string(),
                    detail: json!({"validation": report}),
                });
            }
            let after = Replica::open(CLIENT, &exported)?.deck()?;
            std::fs::write(out, &exported).map_err(|e| failure("io", format!("{out}: {e}")))?;
            print(&Applied {
                applied: commands.len(),
                made: made
                    .into_iter()
                    .map(|id| written(&before, &after, id?))
                    .collect(),
            });
            Ok(())
        }
        ["validate", deck] => {
            let report = validate_package(&read(deck)?);
            print(&report);
            match report.valid {
                true => Ok(()),
                false => Err(failure(
                    "invalid_package",
                    format!("{deck} is not a valid package"),
                )),
            }
        }
        ["render", deck, "--out", out] | ["render", "--out", out, deck] => {
            let mut replica = Replica::open(CLIENT, &read(deck)?)?;
            let slides = replica.deck()?.slides;
            let pages = replica.render()?;
            let dir = std::path::Path::new(out);
            std::fs::create_dir_all(dir).map_err(|e| failure("io", format!("{out}: {e}")))?;
            let mut rendered = Rendered { slides: Vec::new() };
            for (n, (slide, page)) in slides.into_iter().zip(pages).enumerate() {
                let file = format!("slide-{}.svg", n + 1);
                let path = dir.join(&file);
                std::fs::write(&path, page)
                    .map_err(|e| failure("io", format!("{}: {e}", path.display())))?;
                rendered.slides.push(RenderedSlide { id: slide.id, file });
            }
            print(&rendered);
            Ok(())
        }
        ["schema"] => {
            print(&schemars::schema_for!(Schema));
            Ok(())
        }
        _ => Err(failure("usage", USAGE)),
    }
}

/// A node's ID in the written deck. The written deck is a new file, where a
/// slide made in this run has an ID from the file. Slides keep their order.
fn written(before: &Deck, after: &Deck, id: NodeId) -> Option<NodeId> {
    let (slide, rest) = match id.as_str().split_once('/') {
        Some((slide, rest)) => (slide, format!("/{rest}")),
        None => (id.as_str(), String::new()),
    };
    let place = before.slides.iter().position(|s| s.id.as_str() == slide)?;
    Some(NodeId::from(
        format!("{}{rest}", after.slides[place].id).as_str(),
    ))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(failure) = run(&args) {
        let mut error = failure.detail;
        error["code"] = match error.get("code") {
            // A refusal says which kind it is.
            Some(code) => code.clone(),
            None => json!(failure.code),
        };
        error["message"] = json!(failure.message);
        eprintln!(
            "{}",
            serde_json::to_string_pretty(&json!({"error": error})).expect("JSON")
        );
        std::process::exit(1);
    }
}
