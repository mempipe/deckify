// The editor with its interface: a toolbar, the slide list, the slide being
// edited, a toast for what the engine refuses, and a status bar. Every edit
// is a batch of engine commands through the session; the engine reads the
// deck and draws its slides again.

import { Menu } from "@base-ui/react/menu";
import { Toast } from "@base-ui/react/toast";
import { Toolbar } from "@base-ui/react/toolbar";
import { Tooltip } from "@base-ui/react/tooltip";
import { Download, Plus, Redo2, Trash2, Undo2 } from "lucide-react";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type KeyboardEvent,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
  type ReactElement,
  type RefObject,
} from "react";
import { deckFonts, type DeckFont } from "../fonts.ts";
import { formatted, formatting, look, whole, type TextFormat } from "../format.ts";
import { VIEW_ONLY, type DeckSession, type Presence } from "../session.ts";
import { domAt, placeAt, plan, type Edit, type Place, type Selected } from "../text.ts";
import type { Command, Deck, NodeId, Shape, Slide } from "../types.ts";
import { Button, Gate } from "./Button.tsx";
import { FormatControls, LINKED, type SelectedText } from "./FormatControls.tsx";

export interface DeckEditorProps {
  session: DeckSession;
  /** `"view"` shows the deck and changes nothing. */
  mode?: "edit" | "view";
  /** The name the downloaded PPTX takes. */
  fileName?: string;
  /** Who else is in a shared deck, from `connect`'s `presence`. */
  presence?: Presence;
  /** Files that stand in for fonts the deck names, where the browser does not have them. */
  fonts?: readonly DeckFont[];
  /** Called with everything the editor says in a toast, such as why the engine refused an edit. */
  onNotice?: (message: string) => void;
}

const EMU_PER_POINT = 12700;

const SHORTCUTS: Record<string, "bold" | "italic" | "underline"> = { b: "bold", i: "italic", u: "underline" };

export function DeckEditor(props: DeckEditorProps): ReactElement {
  const toasts = useMemo(() => Toast.createToastManager(), []);
  return (
    <Toast.Provider toastManager={toasts} timeout={5000}>
      <Tooltip.Provider delay={300}>
        <Editor
          {...props}
          notice={(description) => {
            toasts.add({ description });
            props.onNotice?.(description);
          }}
        />
        <Toasts />
      </Tooltip.Provider>
    </Toast.Provider>
  );
}

function Toasts() {
  const { toasts } = Toast.useToastManager();
  return (
    <Toast.Portal>
      <Toast.Viewport className="deckify-toasts">
        {toasts.map((toast) => (
          <Toast.Root key={toast.id} toast={toast} className="deckify-toast">
            <Toast.Description />
          </Toast.Root>
        ))}
      </Toast.Viewport>
    </Toast.Portal>
  );
}

function Editor({ session, mode = "edit", fileName, presence, fonts, notice }: DeckEditorProps & { notice(message: string): void }) {
  useSyncExternalStore(
    useCallback((changed: () => void) => session.subscribe(changed), [session]),
    () => session.version,
  );
  const deck = session.deck;
  const { draw } = useFonts(fonts);
  const drawn = session.slides;
  const slides = useMemo(() => drawn.map(draw), [drawn, draw]);
  const [current, setCurrent] = useState<NodeId | null>(deck.slides[0]?.id ?? null);
  const index = Math.max(0, deck.slides.findIndex((slide) => slide.id === current));
  const slide = deck.slides[index] as Slide | undefined;
  const viewOnly = mode === "view" || !session.canEdit;
  const [text, setText] = useState<SelectedText>();
  const format = useRef<((change: TextFormat) => void) | null>(null);
  const layout = deck.layouts.find((layout) => layout.id === slide?.layout);
  const master = deck.masters.find((master) => master.id === layout?.master);
  const theme = slide?.theme_colors ?? layout?.theme_colors ?? master?.theme_colors ?? [];
  const why = viewOnly ? (session.canEdit ? "Viewing changes nothing" : VIEW_ONLY) : undefined;

  /** Applies a batch, and says why when the engine refuses it. Returns what each command made. */
  const apply = useCallback(
    (commands: Command[]): (NodeId | null)[] | undefined => {
      if (why) {
        notice(why);
        return undefined;
      }
      const applied = session.apply(commands);
      if ("refused" in applied) {
        notice(applied.message);
        return undefined;
      }
      return applied.made;
    },
    [session, notice, why],
  );

  const download = () => {
    const blob = new Blob([session.export() as BlobPart], {
      type: "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    });
    const link = document.createElement("a");
    link.href = URL.createObjectURL(blob);
    link.download = fileName ?? "deck.pptx";
    link.click();
    URL.revokeObjectURL(link.href);
  };

  const undo = () => {
    if (!viewOnly && !session.undo()) notice("Nothing to undo");
  };
  const redo = () => {
    if (!viewOnly && !session.redo()) notice("Nothing to redo");
  };

  const shortcut = (event: KeyboardEvent) => {
    if (viewOnly || event.defaultPrevented || event.nativeEvent.isComposing || event.altKey || !(event.metaKey || event.ctrlKey)) return;
    // A field in the toolbar undoes its own typing.
    if (event.target instanceof HTMLInputElement) return;
    const key = event.key.toLowerCase();
    const property = SHORTCUTS[key];
    // On a Mac, Control with a letter moves the caret.
    const command = /^(Mac|iP)/.test(navigator.platform) ? event.metaKey : event.ctrlKey;
    if (property && command && !event.shiftKey && text?.look) {
      event.preventDefault();
      if (property === "underline" && text.look.link) return notice(LINKED);
      return format.current?.({ [property]: text.look[property] !== true });
    }
    if (key !== "z" && key !== "y") return;
    event.preventDefault();
    if (key === "y" || event.shiftKey) redo();
    else undo();
  };

  return (
    <div className="deckify-editor" data-mode={viewOnly ? "view" : "edit"} onKeyDown={shortcut}>
      <Toolbar.Root className="deckify-toolbar">
        <Menu.Root modal={false}>
          <Gate reason={why}>
            <Menu.Trigger className="deckify-button deckify-wide" data-deckify="add-slide" disabled={!!why}>
              <Plus size={16} aria-hidden /> Slide
            </Menu.Trigger>
          </Gate>
          <Menu.Portal>
            <Menu.Positioner className="deckify-positioner" sideOffset={4} align="start">
              <Menu.Popup className="deckify-menu">
                {deck.layouts.map((layout) => (
                  <Menu.Item
                    key={layout.id}
                    className="deckify-menu-item"
                    onClick={() => {
                      const made = apply([{ type: "add_slide", layout: layout.id, after: slide?.id ?? null }]);
                      if (made?.[0]) setCurrent(made[0]);
                    }}
                  >
                    {layout.name ?? layout.kind ?? layout.id}
                  </Menu.Item>
                ))}
              </Menu.Popup>
            </Menu.Positioner>
          </Menu.Portal>
        </Menu.Root>
        <Button
          name="delete-slide"
          label="Delete slide"
          reason={why ?? (slide ? undefined : "There is no slide")}
          onClick={() => {
            if (!slide) return;
            const next = deck.slides[index + 1] ?? deck.slides[index - 1];
            if (apply([{ type: "delete_slide", slide: slide.id }])) setCurrent(next?.id ?? null);
          }}
        >
          <Trash2 size={16} aria-hidden />
        </Button>
        <Toolbar.Separator className="deckify-separator" />
        <Button name="undo" label="Undo" reason={why} onClick={undo}>
          <Undo2 size={16} aria-hidden />
        </Button>
        <Button name="redo" label="Redo" reason={why} onClick={redo}>
          <Redo2 size={16} aria-hidden />
        </Button>
        <Toolbar.Separator className="deckify-separator" />
        <FormatControls text={text} reason={why} theme={theme} format={(change) => format.current?.(change)} notice={notice} />
        <Toolbar.Separator className="deckify-separator" />
        <Button name="download" label="Download" onClick={download}>
          <Download size={16} aria-hidden />
        </Button>
      </Toolbar.Root>
      <div className="deckify-body">
        <SlideList deck={deck} slides={slides} current={index} viewOnly={viewOnly} select={setCurrent} apply={apply} />
        {slide ? (
          <Stage
            key={`${slide.id}:${viewOnly}`}
            session={session}
            slide={slide}
            svg={slides[index]}
            viewOnly={viewOnly}
            apply={apply}
            notice={notice}
            select={setText}
            format={format}
          />
        ) : (
          <div className="deckify-stage deckify-empty">This deck has no slides.</div>
        )}
      </div>
      <div className="deckify-status">
        <span>{slide ? `Slide ${index + 1} of ${deck.slides.length}` : "No slides"}</span>
        {presence && (
          <span className="deckify-people" data-status={presence.status}>
            {presence.people.map((person) => person.name + (person.self ? " (you)" : "")).join(", ")}
          </span>
        )}
      </div>
    </div>
  );
}

/** Keeps a host's fonts on the page while the editor shows. */
function useFonts(given: readonly DeckFont[] = []) {
  // A host may write the list inline, which makes a new one each time it draws.
  const list = JSON.stringify(given);
  const fonts = useMemo(() => deckFonts(JSON.parse(list)), [list]);
  useLayoutEffect(() => fonts.add(), [fonts]);
  return fonts;
}

// The page's text styles must not reach a drawing. `all` leaves direction out.
const PICTURE_STYLE = `
[inert] { all: initial; display: block; direction: ltr; visibility: inherit; }
svg { display: block; width: 100%; height: auto; }
rect[stroke="#4a7fc1"][stroke-dasharray="3 2"] { visibility: hidden; }
table { outline: none !important; }`;

/**
 * A slide in the list. Drawings number their fills and clip paths alike, so
 * each has a shadow root to keep its own IDs in. The page's fonts still reach it.
 */
function SlidePicture({ svg, label }: { svg: string; label: string }) {
  const host = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const element = host.current;
    if (!element) return;
    const root = element.shadowRoot ?? element.attachShadow({ mode: "open" });
    root.innerHTML = `<style>${PICTURE_STYLE}</style><div inert>${svg}</div>`;
  }, [svg]);
  return <div ref={host} className="deckify-slide-picture" role="img" aria-label={label} />;
}

function SlideList(props: {
  deck: Deck;
  slides: string[];
  current: number;
  viewOnly: boolean;
  select(slide: NodeId): void;
  apply(commands: Command[]): (NodeId | null)[] | undefined;
}) {
  const { deck, slides, current, select, apply } = props;
  const dragged = useRef<number | null>(null);
  const movable = !props.viewOnly && !deck.slide_order_locked;
  const drop = (target: number) => {
    const from = dragged.current;
    dragged.current = null;
    if (from === null || from === target) return;
    // Dropped on a slide below, it goes after that slide; above, before it.
    const after = target > from ? deck.slides[target].id : (deck.slides[target - 1]?.id ?? null);
    apply([{ type: "move_slide", slide: deck.slides[from].id, after }]);
  };
  return (
    <ol className="deckify-slides" aria-label="Slides">
      {deck.slides.map((slide, i) => (
        <li
          key={slide.id}
          className="deckify-slide"
          tabIndex={-1}
          data-current={i === current || undefined}
          draggable={movable}
          title={deck.slide_order_locked ?? undefined}
          onDragStart={() => (dragged.current = i)}
          onDragOver={(event) => movable && event.preventDefault()}
          onDrop={(event) => {
            event.preventDefault();
            drop(i);
          }}
          onClick={() => select(slide.id)}
        >
          <span className="deckify-slide-number">{i + 1}</span>
          <SlidePicture svg={slides[i]} label={`Slide ${i + 1}`} />
        </li>
      ))}
    </ol>
  );
}

/** A shape's place on the stage, in the stage's pixels. */
interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

type Drag =
  | { kind: "move"; x: number; y: number; dx: number; dy: number }
  | { kind: "resize"; handle: string; x: number; y: number; dx: number; dy: number };

const HANDLES = ["nw", "n", "ne", "e", "se", "s", "sw", "w"] as const;

function shapes(slide: Slide): Map<NodeId, Shape> {
  const all = new Map<NodeId, Shape>();
  const walk = (list: Shape[]) => {
    for (const shape of list) {
      all.set(shape.id, shape);
      walk(shape.children ?? []);
    }
  };
  walk(slide.shapes);
  return all;
}

/** What the browser has selected, when it is drawn text in `host`. */
function selectedIn(host: Element | null): Selected | undefined {
  const selection = getSelection();
  if (!selection?.anchorNode || !selection.focusNode || !host?.contains(selection.anchorNode)) return undefined;
  const anchor = placeAt(selection.anchorNode, selection.anchorOffset);
  const focus = placeAt(selection.focusNode, selection.focusOffset);
  return anchor && focus && { anchor, focus };
}

/** What is selected in the text being edited. `typing` is formatting set at a caret, for what is typed there. */
interface Chosen extends Selected {
  typing?: TextFormat;
}

const samePlace = (a: Place, b: Place) => a.paragraph === b.paragraph && a.offset === b.offset;

/** `was`, unless the browser now has something else selected. */
function latest(was: Chosen | null, now: Selected | undefined): Chosen | null {
  if (!now || (was && samePlace(was.anchor, now.anchor) && samePlace(was.focus, now.focus))) return was;
  return now;
}

/** The slide being edited, drawn by the engine, with handles and text editing on it. */
function Stage(props: {
  session: DeckSession;
  slide: Slide;
  svg: string;
  viewOnly: boolean;
  apply(commands: Command[]): (NodeId | null)[] | undefined;
  notice(message: string): void;
  /** Called with the text that formatting would change, each time it changes. */
  select(text: SelectedText | undefined): void;
  /** Set to what formats that text. */
  format: RefObject<((change: TextFormat) => void) | null>;
}) {
  const { session, slide, svg, viewOnly, apply, notice, select } = props;
  const stage = useRef<HTMLDivElement>(null);
  const drawing = useRef<HTMLDivElement>(null);
  const byId = useMemo(() => shapes(slide), [slide]);
  const [selected, setSelected] = useState<NodeId | null>(null);
  const [editing, setEditing] = useState<NodeId | null>(null);
  const [box, setBox] = useState<Box | null>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  /** Where a change leaves the selection. Otherwise preserve the selection just before a redraw. */
  const pending = useRef<Selected | null>(null);
  /** Kept while a toolbar control has the focus. */
  const [chosen, setChosen] = useState<Chosen | null>(null);
  /** Where a double-click asked for the caret, found once editing has removed the selection's cover. */
  const clicked = useRef<{ x: number; y: number } | null>(null);
  /** Where a composition started, which the composed text replaces. */
  const composing = useRef<{ start: Place; end: Place } | null>(null);
  /** Bumped to draw the slide again when the browser changed the drawing itself, as a composition does. */
  const [redraws, setRedraws] = useState(0);

  const shape = selected ? byId.get(selected) : undefined;
  const element = useCallback(
    (id: NodeId) => drawing.current?.querySelector(`[data-shape="${CSS.escape(id)}"]`) ?? null,
    [],
  );

  // The engine's drawing replaces the stage's contents each time it changes.
  useLayoutEffect(() => {
    if (drawing.current) drawing.current.innerHTML = svg;
  }, [svg, redraws]);

  // Measure the selected shape where it is drawn.
  useLayoutEffect(() => {
    const target = selected ? element(selected) : null;
    const container = stage.current;
    if (!target || !container) return setBox(null);
    const outline = target.querySelector(":scope > rect") ?? target;
    const measure = () => {
      const r = outline.getBoundingClientRect();
      const s = container.getBoundingClientRect();
      setBox({ left: r.left - s.left + container.scrollLeft, top: r.top - s.top + container.scrollTop, width: r.width, height: r.height });
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(container);
    return () => observer.disconnect();
  }, [selected, svg, redraws, element]);

  // Make the shape being edited editable where it is drawn, and put the caret back.
  useLayoutEffect(() => {
    if (!editing) return;
    const host = element(editing)?.querySelector("foreignObject > div") as HTMLElement | null;
    if (!host) return setEditing(null);
    host.contentEditable = "true";
    host.spellcheck = false;
    const selection = getSelection();
    let next = pending.current;
    pending.current = null;
    if (clicked.current || next) host.focus({ preventScroll: true });
    if (clicked.current) {
      const { x, y } = clicked.current;
      clicked.current = null;
      const position = document.caretPositionFromPoint?.(x, y);
      const place = position && placeAt(position.offsetNode, position.offset);
      next = place ? { anchor: place, focus: place } : null;
    }
    if (next) {
      const anchor = domAt(host, next.anchor);
      const focus = domAt(host, next.focus);
      if (anchor && focus) selection?.setBaseAndExtent(anchor.node, anchor.offset, focus.node, focus.offset);
    }
    return () => {
      if (!pending.current && document.activeElement === host) pending.current = selectedIn(host) ?? null;
      host.removeAttribute("contenteditable");
      host.removeAttribute("spellcheck");
    };
  }, [editing, svg, redraws, element]);

  useEffect(() => {
    if (!editing) return;
    const changed = () => {
      if (composing.current) return;
      const now = selectedIn(element(editing));
      setChosen((was) => latest(was, now));
    };
    document.addEventListener("selectionchange", changed);
    return () => document.removeEventListener("selectionchange", changed);
  }, [editing, element]);

  useLayoutEffect(() => {
    session.selection = () => {
      const host = editing && element(editing);
      const at = host ? latest(chosen, selectedIn(host)) : null;
      if (!host || !at) return undefined;
      const moved = (to: Selected) => {
        // One that stayed in place may not be drawn again.
        if (samePlace(at.anchor, to.anchor) && samePlace(at.focus, to.focus)) return;
        const typing = host.contains(document.activeElement);
        if (typing) pending.current = to;
        // A toolbar control has nothing to format once the selected text is gone.
        const gone = !samePlace(at.anchor, at.focus) && samePlace(to.anchor, to.focus);
        setChosen(gone && !typing ? null : { ...at, ...to });
      };
      return { at, moved };
    };
    return () => {
      session.selection = undefined;
    };
  });

  const text = shape?.text;
  const range = useMemo(() => (editing ? chosen : text?.paragraphs.length ? whole(text) : null), [editing, chosen, text]);
  const selectedText = useMemo((): SelectedText | undefined => {
    if (!text) return undefined;
    if (text.support !== "editable") return { reason: text.reason ?? "This text cannot be edited" };
    const found = range ? look(text, range.anchor, range.focus) : undefined;
    return { look: found && formatted(found, chosen?.typing ?? {}) };
  }, [text, range, chosen]);
  useEffect(() => {
    select(selectedText);
    return () => select(undefined);
  }, [select, selectedText]);

  useEffect(() => {
    props.format.current = (change) => {
      // The browser reports a new selection a moment after it is made, and a shortcut can come first.
      const at: Chosen | null = editing ? latest(chosen, selectedIn(element(editing))) : range;
      if (!text || !at) return;
      const commands = formatting(text, at.anchor, at.focus, change);
      if (commands.length) apply(commands);
      else if (editing) setChosen({ ...at, typing: { ...at.typing, ...change } });
      // Back to the slide, with the same text selected, even when it is drawn as it was.
      if (editing) pending.current = at;
      else stage.current?.focus({ preventScroll: true });
      setRedraws((n) => n + 1);
    };
  });

  /** The engine's text body of the shape being edited. */
  const body = editing ? byId.get(editing)?.text : undefined;

  /** Applies a text edit at a selection, and keeps the caret where the edit leaves it. */
  const edit = (start: Place | undefined, end: Place | undefined, change: Edit) => {
    if (!body || !start || !end) return;
    const planned = plan(body, start, end, change);
    if (!planned) return;
    const made = apply(planned.commands);
    if (made) {
      const place = planned.caret(made);
      pending.current = { anchor: place, focus: place };
      setChosen(pending.current);
    } else setRedraws((n) => n + 1);
  };

  const onBeforeInput = (event: InputEvent) => {
    if (!editing) return;
    if (event.isComposing || event.inputType === "insertCompositionText") return;
    event.preventDefault();
    const selection = getSelection();
    const target = event.getTargetRanges()[0];
    const range = target ?? (selection?.rangeCount ? selection.getRangeAt(0) : undefined);
    if (!range) return;
    const start = placeAt(range.startContainer, range.startOffset);
    const end = placeAt(range.endContainer, range.endOffset);
    const text = event.data ?? event.dataTransfer?.getData("text/plain") ?? "";
    switch (event.inputType) {
      case "insertText":
      case "insertReplacementText":
      case "insertFromPaste":
      case "insertFromDrop":
        return edit(start, end, { kind: "insert", text, format: chosen?.typing });
      case "insertParagraph":
        return edit(start, end, { kind: "split" });
      case "insertLineBreak":
        return notice("A line break needs a command the engine does not have yet. Enter starts a paragraph.");
      default:
        if (event.inputType.startsWith("delete")) {
          return edit(start, end, { kind: event.inputType.includes("Forward") ? "forward" : "backward" });
        }
    }
  };

  // React's synthetic beforeinput lacks inputType, so listen natively.
  useEffect(() => {
    const host = drawing.current;
    if (!host) return;
    const listener = (event: Event) => onBeforeInput(event as InputEvent);
    const started = () => {
      const selection = getSelection();
      if (!selection?.rangeCount) return;
      const range = selection.getRangeAt(0);
      const start = placeAt(range.startContainer, range.startOffset);
      const end = placeAt(range.endContainer, range.endOffset);
      composing.current = start && end ? { start, end } : null;
    };
    const ended = (event: CompositionEvent) => {
      const at = composing.current;
      composing.current = null;
      // The browser changed the drawing as it composed: draw it again from
      // the engine, then apply what was composed.
      setRedraws((n) => n + 1);
      if (at && event.data) edit(at.start, at.end, { kind: "insert", text: event.data, format: chosen?.typing });
    };
    host.addEventListener("beforeinput", listener);
    host.addEventListener("compositionstart", started);
    host.addEventListener("compositionend", ended);
    return () => {
      host.removeEventListener("beforeinput", listener);
      host.removeEventListener("compositionstart", started);
      host.removeEventListener("compositionend", ended);
    };
  });

  /** The editable shape drawn at a point, looking under the selection's cover. */
  const shapeUnder = (x: number, y: number): Shape | undefined => {
    for (const element of document.elementsFromPoint(x, y)) {
      if (element.closest(".deckify-selection") || !drawing.current?.contains(element)) continue;
      const id = element.closest("[data-shape]")?.getAttribute("data-shape");
      const found = id ? byId.get(id) : undefined;
      if (found?.support === "editable") return found;
    }
    return undefined;
  };

  const shapeAt = (event: { target: EventTarget | null; clientX: number; clientY: number }): Shape | undefined => {
    const element = event.target as Element | null;
    // The selection covers its shape: a click on the cover is on whatever is drawn under it.
    if (element?.closest?.(".deckify-selection")) return shapeUnder(event.clientX, event.clientY) ?? byId.get(selected ?? "");
    const id = element?.closest?.("[data-shape]")?.getAttribute("data-shape");
    const found = id ? byId.get(id) : undefined;
    return found?.support === "editable" ? found : undefined;
  };

  const onPointerDown = (event: ReactPointerEvent) => {
    const hit = shapeAt(event);
    if (editing && hit?.id === editing) return;
    setEditing(null);
    setChosen(null);
    setSelected(hit?.id ?? null);
  };

  const onDoubleClick = (event: ReactMouseEvent) => {
    const hit = shapeAt(event);
    if (viewOnly || !hit?.text || hit.id === editing) return;
    if (hit.text.support !== "editable") return notice(hit.text.reason ?? "This text cannot be edited");
    clicked.current = { x: event.clientX, y: event.clientY };
    setSelected(hit.id);
    setEditing(hit.id);
    setChosen(null);
  };

  /** How many EMU of the shape's own space one stage pixel is, across and down. */
  const scale = (target: Shape): [number, number] => {
    const svgElement = drawing.current?.querySelector("svg");
    const pixelsPerPoint = svgElement?.getScreenCTM()?.a ?? 1;
    // A shape in a group is drawn scaled by the group. Its outline is drawn
    // at its frame, so the outline's size in points over the frame's gives
    // the group's scale.
    const outline = element(target.id)?.querySelector(":scope > rect");
    const frame = target.frame;
    const drawn = (name: "width" | "height") => Number(outline?.getAttribute(name)) * EMU_PER_POINT;
    const across = frame?.width ? drawn("width") / frame.width || 1 : 1;
    const down = frame?.height ? drawn("height") / frame.height || 1 : 1;
    return [EMU_PER_POINT / pixelsPerPoint / across, EMU_PER_POINT / pixelsPerPoint / down];
  };

  const startDrag = (event: ReactPointerEvent, kind: "move" | string) => {
    if (!shape || viewOnly || editing) return;
    event.stopPropagation();
    // Another shape drawn under the cover is chosen, not dragged.
    const under = kind === "move" ? shapeUnder(event.clientX, event.clientY) : undefined;
    if (under && under.id !== shape.id) return setSelected(under.id);
    (event.target as Element).setPointerCapture(event.pointerId);
    setDrag(kind === "move" ? { kind: "move", x: event.clientX, y: event.clientY, dx: 0, dy: 0 } : { kind: "resize", handle: kind, x: event.clientX, y: event.clientY, dx: 0, dy: 0 });
  };

  const onDragMove = (event: ReactPointerEvent) => {
    if (drag) setDrag(draggedTo(drag, event));
  };

  const endDrag = (event: ReactPointerEvent) => {
    // The last movement may not be drawn yet, so the release says how far it went.
    const done = drag && draggedTo(drag, event);
    setDrag(null);
    const frame = shape?.frame;
    if (!done || !shape || !frame || (done.dx === 0 && done.dy === 0)) return;
    const [sx, sy] = scale(shape);
    const dx = Math.round(done.dx * sx);
    const dy = Math.round(done.dy * sy);
    if (done.kind === "move") {
      apply([{ type: "move_shape", shape: shape.id, x: frame.x + dx, y: frame.y + dy }]);
      return;
    }
    const h = done.handle;
    const left = h.includes("w") ? dx : 0;
    const top = h.includes("n") ? dy : 0;
    const width = Math.max(0, frame.width + (h.includes("e") ? dx : 0) - left);
    const height = Math.max(0, frame.height + (h.includes("s") ? dy : 0) - top);
    const commands: Command[] = [{ type: "resize_shape", shape: shape.id, width, height }];
    if (left || top) commands.unshift({ type: "move_shape", shape: shape.id, x: frame.x + left, y: frame.y + top });
    apply(commands);
  };

  /** The box as the drag in progress would leave it. */
  const shown = box && drag ? dragged(box, drag) : box;
  const frame = shape?.frame;
  const movable = !viewOnly && !editing && !!frame && !frame.move_locked;
  const resizable = !viewOnly && !editing && !!frame && !frame.resize_locked;

  return (
    <div className="deckify-stage" tabIndex={-1} ref={stage} onPointerDown={onPointerDown} onDoubleClick={onDoubleClick}>
      <div className="deckify-drawing" ref={drawing} data-editing={editing ?? undefined} />
      {shown && (
        <div
          className="deckify-selection"
          data-editing={editing ? "" : undefined}
          style={{ left: shown.left, top: shown.top, width: shown.width, height: shown.height }}
          title={!editing && frame ? (frame.move_locked ?? undefined) : undefined}
        >
          {movable && (
            <div
              className="deckify-move"
              onPointerDown={(event) => startDrag(event, "move")}
              onPointerMove={onDragMove}
              onPointerUp={endDrag}
              onDoubleClick={onDoubleClick}
            />
          )}
          {resizable &&
            HANDLES.map((handle) => (
              <div
                key={handle}
                className="deckify-handle"
                data-handle={handle}
                onPointerDown={(event) => startDrag(event, handle)}
                onPointerMove={onDragMove}
                onPointerUp={endDrag}
              />
            ))}
        </div>
      )}
    </div>
  );
}

function draggedTo(drag: Drag, { clientX, clientY }: ReactPointerEvent): Drag {
  return { ...drag, dx: clientX - drag.x, dy: clientY - drag.y };
}

function dragged(box: Box, drag: Drag): Box {
  if (drag.kind === "move") return { ...box, left: box.left + drag.dx, top: box.top + drag.dy };
  const h = drag.handle;
  const left = h.includes("w") ? drag.dx : 0;
  const top = h.includes("n") ? drag.dy : 0;
  return {
    left: box.left + left,
    top: box.top + top,
    width: Math.max(0, box.width + (h.includes("e") ? drag.dx : 0) - left),
    height: Math.max(0, box.height + (h.includes("s") ? drag.dy : 0) - top),
  };
}
