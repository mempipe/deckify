// A typed facade over the wasm-bindgen output in ./pkg. The same module runs
// in Node and in the browser; only how the .wasm bytes are obtained differs.

import init, { DeckReplica, initSync, notices, sharedFormat, validate } from "./pkg/deckify_engine_wasm.js";
import type { Command, Deck, NodeId, Refusal, ValidationReport } from "./types.ts";

/** What a batch of commands did: what each made, or why the engine refused the whole batch, in its words. */
export type Applied = { made: (NodeId | null)[] } | { refused: Refusal; message: string };

/**
 * One person's replica of a deck: the base PPTX and the shared editing
 * state, kept in step with others by Yjs v1 updates.
 */
export interface DeckShared {
  /** The deck as the shared state reads now. */
  inspect(): Deck;
  /** Each slide the deck shows, drawn as SVG, in order. */
  render(): string[];
  /** A batch of commands as one change: all of them, or none if the engine refuses one. */
  apply(commands: Command[]): Applied;
  /** Takes back this person's last change, and nobody else's. False if there is none. */
  undo(): boolean;
  redo(): boolean;
  /** The whole state, which is also an update for a replica with nothing. */
  save(): Uint8Array;
  stateVector(): Uint8Array;
  updateSince(stateVector: Uint8Array): Uint8Array;
  /** What this person's own changes wrote since this was last called, to send. */
  takeUpdate(): Uint8Array | undefined;
  applyUpdate(update: Uint8Array): void;
  /** The deck as a PPTX. */
  export(): Uint8Array;
  free(): void;
}

export interface DeckEngine {
  /** License notices for the engine and its embedded files. */
  notices(): string;
  /** Prefixes every room name, so a server never mixes states of different formats. */
  readonly roomPrefix: string;
  /** Opens a PPTX as Yjs client `clientId`, which no one else in the session uses. */
  open(clientId: number, bytes: Uint8Array): DeckShared;
  /** Opens a PPTX and joins the session whose state `state` is. */
  join(clientId: number, bytes: Uint8Array, state: Uint8Array): DeckShared;
  validate(bytes: Uint8Array): ValidationReport;
}

function shared(replica: DeckReplica): DeckShared {
  return {
    inspect: () => JSON.parse(replica.inspect()) as Deck,
    render: () => JSON.parse(replica.render()) as string[],
    apply: (commands) => JSON.parse(replica.apply(JSON.stringify(commands))) as Applied,
    undo: () => replica.undo(),
    redo: () => replica.redo(),
    save: () => replica.save(),
    stateVector: () => replica.stateVector(),
    updateSince: (stateVector) => replica.updateSince(stateVector),
    takeUpdate: () => replica.takeUpdate() ?? undefined,
    applyUpdate: (update) => replica.applyUpdate(update),
    export: () => replica.export(),
    free: () => replica.free(),
  };
}

function engine(): DeckEngine {
  return {
    roomPrefix: `${sharedFormat()}:`,
    notices,
    open: (clientId, bytes) => shared(DeckReplica.open(clientId, bytes)),
    join: (clientId, bytes, state) => shared(DeckReplica.join(clientId, bytes, state)),
    validate: (bytes) => JSON.parse(validate(bytes)) as ValidationReport,
  };
}

/**
 * Loads the engine. In Node, pass the .wasm bytes. In a browser, pass its
 * URL, or nothing to fetch it beside the package's modules.
 */
export async function loadDeckEngine(wasm?: BufferSource | URL | string): Promise<DeckEngine> {
  if (wasm instanceof ArrayBuffer || ArrayBuffer.isView(wasm)) {
    initSync({ module: wasm });
  } else {
    await init(wasm === undefined ? undefined : { module_or_path: wasm });
  }
  return engine();
}
