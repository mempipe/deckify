// The demo page: the editor package's DeckEditor, and the panel the demo adds
// around it. It opens a sample or a file alone, shares the open deck through
// the collaboration server, and joins a shared deck.
//
// The address says what is open: `fixture=` names a sample, opened alone.
// `room=` names a shared room, with `key=` for someone who may change it.

import { useCallback, useEffect, useState, type ChangeEvent } from "react";
import { createRoot } from "react-dom/client";
import { loadDeckEngine } from "@mempipe/deckify-editor/engine";
import type { DeckFont } from "@mempipe/deckify-editor/fonts";
import { DeckEditor } from "@mempipe/deckify-editor/react";
import { alone, connect, guest, type DeckSession, type Presence } from "@mempipe/deckify-editor/session";
import "@mempipe/deckify-editor/styles.css";

declare const SAMPLES: string[];
declare const FONTS: DeckFont[];

const engine = await loadDeckEngine(new URL("./deckify_engine_wasm_bg.wasm", import.meta.url));
const user = guest();

interface Opened {
  session: DeckSession;
  name: string;
  sample: string | null;
  shared: { room: string; key: string | null; leave(): void } | null;
}

async function fetchBytes(path: string): Promise<Uint8Array> {
  const response = await fetch(path);
  if (!response.ok) throw new Error(`${path}: ${await response.text()}`);
  return new Uint8Array(await response.arrayBuffer());
}

function Demo() {
  const [opened, setOpened] = useState<Opened | null>(null);
  const [presence, setPresence] = useState<Presence | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const show = useCallback((next: Opened, address: string) => {
    setOpened((previous) => {
      previous?.shared?.leave();
      previous?.session.replica.free();
      return next;
    });
    setError(null);
    history.replaceState(null, "", address);
  }, []);

  const attempt = useCallback(async (what: string, open: () => Promise<void>) => {
    setBusy(true);
    try {
      await open();
    } catch (e) {
      setError(`Could not open ${what}: ${(e as Error).message}`);
    } finally {
      setBusy(false);
    }
  }, []);

  const openAlone = useCallback(
    (bytes: Uint8Array, name: string, sample: string | null) => {
      setPresence(undefined);
      show({ session: alone(engine, bytes), name, sample, shared: null }, sample ? `?fixture=${sample}` : "?");
    },
    [show],
  );

  const join = useCallback(
    async (room: string, key: string | null) => {
      const response = await fetch(`/room/${room}.pptx`);
      if (!response.ok) throw new Error(await response.text());
      const base = new Uint8Array(await response.arrayBuffer());
      const name = decodeURIComponent(response.headers.get("X-Document-Name") ?? "deck.pptx");
      const url = `${location.protocol === "https:" ? "wss" : "ws"}://${location.host}/collab`;
      const { session, provider } = await connect(engine, { url, room, key: key ?? undefined, base, user, presence: setPresence });
      show(
        { session, name, sample: null, shared: { room, key: session.canEdit ? key : null, leave: () => provider.destroy() } },
        `?room=${room}${session.canEdit && key ? `&key=${key}` : ""}`,
      );
    },
    [show],
  );

  useEffect(() => {
    const params = new URLSearchParams(location.search);
    const room = params.get("room");
    const sample = params.get("fixture") ?? SAMPLES[0];
    if (room) void attempt("the shared deck", () => join(room, params.get("key")));
    else void attempt(sample, async () => openAlone(await fetchBytes(`../fixtures/${sample}`), sample.split("/").pop()!, sample));
  }, [attempt, join, openAlone]);

  const share = () =>
    attempt("a shared room", async () => {
      if (!opened) return;
      const body = opened.session.export() as BodyInit;
      const response = await fetch(`/share?name=${encodeURIComponent(opened.name)}`, { method: "POST", body });
      if (!response.ok) throw new Error(await response.text());
      const { room, key } = (await response.json()) as { room: string; key: string };
      await join(room, key);
    });

  const pick = (event: ChangeEvent<HTMLInputElement>) => {
    const chosen = event.target.files?.[0];
    if (!chosen) return;
    void attempt(chosen.name, async () => openAlone(new Uint8Array(await chosen.arrayBuffer()), chosen.name, null));
  };

  const shared = opened?.shared;
  const link = shared && `${location.origin}${location.pathname}?room=${shared.room}${shared.key ? `&key=${shared.key}` : ""}`;

  return (
    <div className="demo">
      <aside className="demo-panel">
        <h1>deckify</h1>
        <label className="demo-button">
          Open a PPTX
          <input type="file" accept=".pptx" hidden onChange={pick} />
        </label>
        <button type="button" className="demo-button" id="share" disabled={busy || !opened || !!shared} onClick={() => void share()}>
          {shared ? "Shared" : "Share"}
        </button>
        {link && (
          <p className="demo-note">
            {shared.key ? "Anyone with this link can edit:" : "You are viewing a shared deck."}
            {shared.key && <input className="demo-link" readOnly value={link} onFocus={(e) => e.target.select()} />}
          </p>
        )}
        <h2>Samples</h2>
        <nav className="demo-samples">
          {SAMPLES.map((sample) => (
            <a key={sample} href={`?fixture=${sample}`} aria-current={opened?.sample === sample ? "true" : undefined}>
              {sample}
            </a>
          ))}
        </nav>
        <p><a href="./dist/NOTICES.txt" target="_blank" rel="noreferrer">Licenses and notices</a></p>
        {error && <p className="demo-error">{error}</p>}
      </aside>
      <main className="demo-main">
        {opened && (
          <DeckEditor
            key={opened.shared?.room ?? opened.sample ?? opened.name}
            session={opened.session}
            fileName={opened.name}
            presence={presence}
            fonts={FONTS}
          />
        )}
      </main>
    </div>
  );
}

createRoot(document.getElementById("app")!).render(<Demo />);
