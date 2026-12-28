//! WebAssembly bindings: the replica, exposed to JavaScript.
//!
//! Structured results cross the boundary as JSON strings. Text offsets are
//! Unicode scalar values, as in the Rust API, not UTF-16 units.

use deckify_engine::{Command, Point};
use deckify_engine_yrs::{Held, Replica, ReplicaError};
use serde_json::json;
use wasm_bindgen::prelude::*;

fn js_error(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

/// Third-party notices travel with the module even when a host moves it.
#[wasm_bindgen]
pub fn notices() -> String {
    include_str!("../../deckify-cli/NOTICES.md").to_owned()
}

/// One person's replica of a deck, synchronized through Yrs.
#[wasm_bindgen]
pub struct DeckReplica {
    inner: Replica,
    held: Option<Held>,
}

#[wasm_bindgen]
impl DeckReplica {
    /// Opens a PPTX as Yrs client `client`, which no other replica in the
    /// session uses.
    pub fn open(client: u32, bytes: &[u8]) -> Result<DeckReplica, JsError> {
        let inner = Replica::open(client.into(), bytes).map_err(js_error)?;
        Ok(DeckReplica { inner, held: None })
    }

    /// Opens a PPTX and joins the session another replica saved.
    pub fn join(client: u32, bytes: &[u8], saved: &[u8]) -> Result<DeckReplica, JsError> {
        let inner = Replica::join(client.into(), bytes, saved).map_err(js_error)?;
        Ok(DeckReplica { inner, held: None })
    }

    /// The whole state, which is also an update for a replica with nothing.
    pub fn save(&self) -> Vec<u8> {
        self.inner.save()
    }

    #[wasm_bindgen(js_name = applyUpdate)]
    pub fn apply_update(&mut self, update: &[u8]) -> Result<(), JsError> {
        self.inner.apply_update(update).map_err(js_error)
    }

    #[wasm_bindgen(js_name = takeUpdate)]
    pub fn take_update(&mut self) -> Result<Option<Vec<u8>>, JsError> {
        self.inner.take_update().map_err(js_error)
    }

    /// Applies a batch of commands, given as JSON. Returns JSON: `{"made"}`,
    /// what each command made, or `{"refused", "message"}`, the engine's
    /// refusal and what it says. A refusal is an answer the editor shows, not
    /// a failure.
    pub fn apply(&mut self, commands: &str) -> Result<String, JsError> {
        let commands: Vec<Command> = serde_json::from_str(commands).map_err(js_error)?;
        match self.inner.apply(&commands) {
            Ok(made) => Ok(json!({ "made": made }).to_string()),
            Err(ReplicaError::Refused(refusal)) => {
                let message = refusal.to_string();
                Ok(json!({ "refused": refusal, "message": message }).to_string())
            }
            Err(e) => Err(js_error(e)),
        }
    }

    /// Holds a selection, given as a JSON array of its two places, until the
    /// next call.
    pub fn hold(&mut self, selected: &str) -> Result<(), JsError> {
        let selected: [Point; 2] = serde_json::from_str(selected).map_err(js_error)?;
        self.held = self.inner.hold(&selected).map_err(js_error)?;
        Ok(())
    }

    /// Where the held selection is now, as a JSON array of its two places, or
    /// nothing when it is gone.
    pub fn held(&mut self) -> Result<Option<String>, JsError> {
        let Some(held) = &self.held else {
            return Ok(None);
        };
        let selected = self.inner.held(held).map_err(js_error)?;
        Ok(selected.map(|places| serde_json::to_string(&places).expect("places serialize")))
    }

    pub fn undo(&mut self) -> bool {
        self.inner.undo()
    }

    pub fn redo(&mut self) -> bool {
        self.inner.redo()
    }

    /// The deck as JSON, as `deckify inspect` prints it.
    pub fn inspect(&mut self) -> Result<String, JsError> {
        let deck = self.inner.deck().map_err(js_error)?;
        Ok(serde_json::to_string(&deck).expect("the deck serializes"))
    }

    /// Each slide the deck shows, drawn as SVG, as a JSON array.
    pub fn render(&mut self) -> Result<String, JsError> {
        let slides = self.inner.render().map_err(js_error)?;
        Ok(serde_json::to_string(&slides).expect("strings serialize"))
    }

    /// The deck as a PPTX.
    pub fn export(&mut self) -> Result<Vec<u8>, JsError> {
        self.inner.export().map_err(js_error)
    }
}

/// The shared-state format this build of the replica writes.
#[wasm_bindgen(js_name = sharedFormat)]
pub fn shared_format() -> String {
    deckify_engine_yrs::FORMAT.to_owned()
}
