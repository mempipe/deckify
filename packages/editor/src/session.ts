// Editing a deck through the engine's Yrs replica, alone or together. Every
// edit is a batch of engine commands applied to the replica, and the replica
// reads the deck and draws its slides. Undo takes back this person's own
// changes.
//
// One person editing alone has a replica and nothing else (`alone`).
//
// People editing together each have a replica, kept in step through a Y.Doc
// (`connect`). A Hocuspocus provider keeps the Y.Doc in step with the server,
// which seeded it from the deck (the demo's collab-server.ts):
//
// - what a local edit, undo or redo wrote to the replica goes into the Y.Doc,
//   which sends it;
// - an update from elsewhere goes from the Y.Doc into the replica.
//
// Updates from elsewhere are applied once per frame, together.

import { HocuspocusProvider, Y } from "./collab-deps.ts";
import type { Applied, DeckEngine, DeckShared } from "./engine.ts";
import type { Selected } from "./text.ts";
import type { Command, Deck } from "./types.ts";

/** The client ID the server seeds with. Browsers never use it. */
export const SEEDER = 1;

export const VIEW_ONLY = "This deck is view only";

const LOCAL = Symbol("replica");

export interface User {
  name: string;
}

export interface Person extends User {
  self: boolean;
}

export interface Presence {
  status: string;
  people: Person[];
}

export class DeckSession {
  /**
   * False when the server made this connection read-only. The server drops
   * what such a connection sends, so a change made here would only show a
   * deck nobody else has.
   */
  readonly canEdit: boolean;
  readonly replica: DeckShared;
  /** Bumped by every change, here or elsewhere, so a view knows to read again. */
  version = 0;
  /** What is selected in the deck's text, and what to call with where it is after an undo or someone else's change. */
  selection?: () => { at: Selected; moved(to: Selected): void } | undefined;
  private readonly ydoc?: Y.Doc;
  private readonly listeners = new Set<() => void>();
  private queued: Uint8Array[] = [];
  private scheduled = false;
  private read: { deck: Deck; slides: string[] } | null = null;

  constructor(replica: DeckShared, { ydoc, canEdit = true }: { ydoc?: Y.Doc; canEdit?: boolean } = {}) {
    this.replica = replica;
    this.canEdit = canEdit;
    this.ydoc = ydoc;
    this.ydoc?.on("update", (update: Uint8Array, origin: unknown) => {
      if (origin === LOCAL) return;
      this.queued.push(update);
      this.schedule();
    });
  }

  /** The deck as it reads now. */
  get deck(): Deck {
    return this.current().deck;
  }

  /** Each slide the deck shows, drawn as SVG, in the deck's order. */
  get slides(): string[] {
    return this.current().slides;
  }

  /** Tells `listener` of every change. Returns what stops it. */
  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  /** Applies a batch of commands as one change, or none of them when the engine refuses one. */
  apply(commands: Command[]): Applied {
    if (!this.canEdit) throw new Error(VIEW_ONLY);
    const applied = this.replica.apply(commands);
    if ("made" in applied) this.sent();
    return applied;
  }

  undo = (): boolean => this.canEdit && this.step(() => this.replica.undo());
  redo = (): boolean => this.canEdit && this.step(() => this.replica.redo());

  /** The deck as a PPTX. */
  export(): Uint8Array {
    return this.replica.export();
  }

  /** Applies the updates from elsewhere that have arrived. */
  resume() {
    if (!this.queued.length) return;
    this.keeping(() => this.replica.applyUpdate(Y.mergeUpdates(this.queued.splice(0))));
    this.changed();
  }

  private current() {
    this.read ??= { deck: this.replica.inspect(), slides: this.replica.render() };
    return this.read;
  }

  private step(change: () => boolean): boolean {
    if (!this.keeping(change)) return false;
    this.sent();
    return true;
  }

  /** Makes a change, and keeps the selection on its text. */
  private keeping<T>(change: () => T): T {
    const selection = this.selection?.();
    if (selection) this.replica.hold(selection.at);
    const changed = change();
    const to = selection && this.replica.held();
    if (to) selection.moved(to);
    return changed;
  }

  /** Sends what a change here wrote, and tells the listeners. */
  private sent() {
    // Taken alone too, or the replica would keep every update it wrote.
    const update = this.replica.takeUpdate();
    if (update && this.ydoc) Y.applyUpdate(this.ydoc, update, LOCAL);
    this.changed();
  }

  private changed() {
    this.read = null;
    this.version += 1;
    for (const listener of this.listeners) listener();
  }

  /**
   * Applies updates from elsewhere at the next frame, so updates that arrive
   * together are applied together. A hidden page gets no frames, so it
   * applies them when it is shown; nobody can see it meanwhile.
   */
  private schedule() {
    if (this.scheduled) return;
    this.scheduled = true;
    frame(() => {
      this.scheduled = false;
      this.resume();
    });
  }
}

const frame = (run: () => void) =>
  typeof requestAnimationFrame === "function" ? requestAnimationFrame(() => run()) : setTimeout(run, 0);

/** A name for someone who has none yet. */
export function guest(): User {
  const n = crypto.getRandomValues(new Uint32Array(1))[0];
  return { name: `Guest ${100 + (n % 900)}` };
}

/** Someone's name from their awareness state, which another browser sets. */
const nameOf = (state: Record<string, unknown>): string => {
  const sent = (state.user as Partial<User> | undefined)?.name;
  return (typeof sent === "string" && sent) || "Someone";
};

// Yjs client IDs are 32-bit; one that matched another replica's would
// corrupt the shared state.
const clientId = () => SEEDER + 1 + (crypto.getRandomValues(new Uint32Array(1))[0] % (2 ** 32 - SEEDER - 1));

/** One person's session on a deck nobody else is editing. */
export function alone(engine: DeckEngine, bytes: Uint8Array): DeckSession {
  return new DeckSession(engine.open(clientId(), bytes));
}

export interface Connection {
  /** The collaboration server's WebSocket URL. */
  url: string;
  /** The shared state's name on the server. */
  room: string;
  /** What the server asks of someone who may change the room. Without it, or with a wrong one, the connection is read-only. */
  key?: string;
  /** The deck the room was shared with. */
  base: Uint8Array;
  user: User;
  presence: (presence: Presence) => void;
}

/**
 * Joins a shared state, and resolves once the server's state has arrived.
 * The session's `canEdit` says whether the server lets this connection
 * change the room. A room the server does not have is reported to
 * `presence` with the status `"refused"`.
 */
export async function connect(
  engine: DeckEngine,
  { url, room, key, base, user, presence }: Connection,
): Promise<{ session: DeckSession; provider: HocuspocusProvider }> {
  const ydoc = new Y.Doc();
  const provider = new HocuspocusProvider({ url, name: `${engine.roomPrefix}${room}`, document: ydoc, token: key ?? "" });
  // A first awareness state has clock 0, which a peer that never saw this
  // client ignores as already known. Setting a field sends clock 1.
  provider.setAwarenessField("user", user);
  let status = "connecting";
  const report = () => {
    const states = provider.awareness?.getStates() ?? new Map();
    const self = provider.awareness?.clientID;
    const people = [...states].map(([client, state]) => ({ name: nameOf(state), self: client === self }));
    presence({ status, people });
  };
  provider.on("status", (event: { status: string }) => {
    status = event.status;
    report();
  });
  provider.awareness?.on("change", report);
  await new Promise<void>((resolve, reject) => {
    const synced = () => {
      provider.off("synced", synced);
      resolve();
    };
    provider.on("synced", synced);
    provider.on("authenticationFailed", ({ reason }: { reason: string }) => {
      provider.destroy();
      status = "refused";
      presence({ status, people: [] });
      reject(new Error(`The server refused this room: ${reason}`));
    });
  });
  const replica = engine.join(clientId(), base, Y.encodeStateAsUpdate(ydoc));
  report();
  const canEdit = provider.authorizedScope === "read-write";
  const session = new DeckSession(replica, { ydoc, canEdit });
  return { session, provider };
}
