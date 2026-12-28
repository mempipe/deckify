// Text editing on the slide. The engine draws each paragraph with its ID, and
// each run, field and line break with where it starts in the paragraph's
// text (`data-paragraph`, `data-start`, `data-field`). A caret in the drawing
// is then a place: a paragraph and an offset in Unicode scalar values, as the
// engine counts them. An edit at a selection becomes engine commands.

import type { TextFormat } from "./format.ts";
import type { Command, NodeId, TextBody } from "./types.ts";

export interface Place {
  paragraph: NodeId;
  offset: number;
}

/** Two places in a text body: where a selection starts, and where it was taken to. */
export interface Selected {
  anchor: Place;
  focus: Place;
}

export type Edit =
  /** Puts text in place of the selection, with `format` set on it. */
  | { kind: "insert"; text: string; format?: TextFormat }
  | { kind: "split" }
  /** Removes the selection, or the character before a caret. */
  | { kind: "backward" }
  /** Removes the selection, or the character after a caret. */
  | { kind: "forward" };

export interface Planned {
  commands: Command[];
  /** Where the caret goes, from what each command made. */
  caret: (made: (NodeId | null)[]) => Place;
}

/** The length of `text` in Unicode scalar values. */
export const length = (text: string): number => [...text].length;

/** Two places in the order of the text: the first and last paragraph they are in, and where in each. */
export function ordered(body: TextBody, start: Place, end: Place) {
  const index = (place: Place) => body.paragraphs.findIndex((p) => p.id === place.paragraph);
  const [a, b] = [index(start), index(end)];
  if (a < 0 || b < 0) return undefined;
  return a > b || (a === b && start.offset > end.offset)
    ? { first: b, last: a, from: end.offset, to: start.offset }
    : { first: a, last: b, from: start.offset, to: end.offset };
}

/**
 * The commands that make `edit` at the selection from `start` to `end`, in
 * `body`. Undefined when the edit changes nothing, such as Backspace at the
 * start of the first paragraph.
 */
export function plan(body: TextBody, start: Place, end: Place, edit: Edit): Planned | undefined {
  const order = body.paragraphs.map((p) => p.id);
  const text = (i: number) => body.paragraphs[i].text;
  const selection = ordered(body, start, end);
  if (!selection) return undefined;
  const { first, last } = selection;
  start = { paragraph: order[first], offset: selection.from };
  end = { paragraph: order[last], offset: selection.to };

  const collapsed = first === last && start.offset === end.offset;
  if (collapsed && edit.kind === "backward") {
    if (start.offset > 0) return remove(order, first, start.offset - 1, first, start.offset, text);
    if (first === 0) return undefined;
    const before = order[first - 1];
    const joint = length(text(first - 1));
    return { commands: [{ type: "join_paragraphs", paragraph: before }], caret: () => ({ paragraph: before, offset: joint }) };
  }
  if (collapsed && edit.kind === "forward") {
    if (start.offset < length(text(first))) return remove(order, first, start.offset, first, start.offset + 1, text);
    if (first === order.length - 1) return undefined;
    return { commands: [{ type: "join_paragraphs", paragraph: order[first] }], caret: () => start };
  }

  const removed = collapsed ? { commands: [], caret: () => start } : remove(order, first, start.offset, last, end.offset, text);
  const at = { paragraph: order[first], offset: start.offset };
  switch (edit.kind) {
    case "insert": {
      const lines = edit.text.split(/\r\n|\r|\n/);
      const whole = lines.join("");
      if (!whole && lines.length === 1) return collapsed ? undefined : removed;
      const commands: Command[] = [...removed.commands];
      if (whole) commands.push({ type: "insert_text", at, text: whole });
      if (whole && edit.format) {
        commands.push({ type: "format_text", paragraph: at.paragraph, start: at.offset, end: at.offset + length(whole), ...edit.format });
      }
      const firstSplit = commands.length;
      // Text may not hold a line ending, so each pasted line after the first
      // is split off. Splitting from the end keeps the earlier offsets.
      let offset = at.offset + length(whole);
      for (let i = lines.length - 1; i > 0; i--) {
        offset -= length(lines[i]);
        commands.push({ type: "split_paragraph", at: { paragraph: at.paragraph, offset } });
      }
      const tail = length(lines[lines.length - 1]);
      return {
        commands,
        // The engine names what each command made as the batch leaves it. The
        // first split, at the last line, made the paragraph that holds it.
        caret: (made) =>
          lines.length === 1
            ? { paragraph: at.paragraph, offset: at.offset + tail }
            : { paragraph: made[firstSplit] ?? at.paragraph, offset: tail },
      };
    }
    case "split":
      return {
        commands: [...removed.commands, { type: "split_paragraph", at }],
        caret: (made) => ({ paragraph: made[made.length - 1] ?? at.paragraph, offset: 0 }),
      };
    default:
      return removed;
  }
}

/** Removes the text from `first` at `from` to `last` at `to`, joining the paragraphs between. */
function remove(
  order: NodeId[],
  first: number,
  from: number,
  last: number,
  to: number,
  text: (i: number) => string,
): Planned {
  const paragraph = order[first];
  const commands: Command[] = [];
  // Joined first, so the text goes in one piece and the engine knows its first character.
  for (let i = first; i < last; i++) {
    commands.push({ type: "join_paragraphs", paragraph });
    to += length(text(i));
  }
  commands.push({ type: "delete_text", paragraph, start: from, end: to });
  return { commands, caret: () => ({ paragraph, offset: from }) };
}

/**
 * Where a selection in `before` is in `after`, the same body once someone else
 * has changed it. It stays on the text it was on. The change is taken to be
 * all that differs between the two, as one piece.
 */
export function follow(before: TextBody, after: TextBody, selected: Selected): Selected {
  // Offsets here count through the whole body, with one between two paragraphs.
  const offsetOf = ({ paragraph, offset }: Place) => {
    const i = before.paragraphs.findIndex((p) => p.id === paragraph);
    return before.paragraphs.slice(0, i).reduce((sum, p) => sum + length(p.text) + 1, offset);
  };
  const placeOf = (offset: number): Place => {
    let i = 0;
    for (; i < after.paragraphs.length - 1 && offset > length(after.paragraphs[i].text); i++) {
      offset -= length(after.paragraphs[i].text) + 1;
    }
    return { paragraph: after.paragraphs[i].id, offset };
  };
  const [a, b] = [before, after].map((body) => [...body.paragraphs.map((p) => p.text).join("\n")]);
  const shorter = Math.min(a.length, b.length);
  let head = 0;
  while (head < shorter && a[head] === b[head]) head++;
  let tail = 0;
  while (tail < shorter && a[a.length - 1 - tail] === b[b.length - 1 - tail]) tail++;
  const inTail = (offset: number) => offset >= a.length - tail;
  const grown = b.length - a.length;

  const [anchor, focus] = [offsetOf(selected.anchor), offsetOf(selected.focus)];
  const [from, to] = [Math.min(anchor, focus), Math.max(anchor, focus)];
  // Text put in right before or after a selection stays outside it.
  const moved = from < to && inTail(from);
  const end = moved || (to > head && inTail(to)) ? to + grown : Math.min(to, head);
  const start = moved ? from + grown : from === to ? end : Math.min(from, head, end);
  const [first, last] = [placeOf(start), placeOf(end)];
  return anchor <= focus ? { anchor: first, focus: last } : { anchor: last, focus: first };
}

/** The place a DOM caret is at, or undefined when it is not in drawn text. */
export function placeAt(node: Node, offset: number): Place | undefined {
  const element = node instanceof Element ? node : node.parentElement;
  const paragraph = element?.closest("[data-paragraph]");
  if (!paragraph) return undefined;
  const id = paragraph.getAttribute("data-paragraph")!;
  if (element?.closest(".bullet")) return { paragraph: id, offset: 0 };
  const inline = element!.closest("[data-start]");
  if (inline && paragraph.contains(inline)) {
    const start = Number(inline.getAttribute("data-start"));
    if (inline.hasAttribute("data-field") || inline.tagName.toLowerCase() === "br") {
      return { paragraph: id, offset: start + (offset > 0 ? 1 : 0) };
    }
    if (offset === 0) return { paragraph: id, offset: start };
    const before = node.nodeType === Node.TEXT_NODE ? (node.textContent ?? "").slice(0, offset) : (inline.textContent ?? "");
    return { paragraph: id, offset: start + length(before) };
  }
  // Between the paragraph's children: the inline after the caret starts
  // there, or the caret is at the end.
  const children = node === paragraph ? [...paragraph.childNodes].slice(offset) : [];
  for (const child of children) {
    if (child instanceof Element && child.hasAttribute("data-start")) {
      return { paragraph: id, offset: Number(child.getAttribute("data-start")) };
    }
  }
  return { paragraph: id, offset: textLength(paragraph) };
}

/** The paragraph's text length, from its last inline. */
function textLength(paragraph: Element): number {
  const inlines = [...paragraph.querySelectorAll("[data-start]")];
  const last = inlines[inlines.length - 1];
  if (!last) return 0;
  const start = Number(last.getAttribute("data-start"));
  if (last.hasAttribute("data-field") || last.tagName.toLowerCase() === "br") return start + 1;
  return start + length(last.textContent ?? "");
}

/** The DOM position of `place` within `root`, or undefined when it is not drawn there. */
export function domAt(root: Element, place: Place): { node: Node; offset: number } | undefined {
  const paragraph = [...root.querySelectorAll("[data-paragraph]")].find(
    (p) => p.getAttribute("data-paragraph") === place.paragraph,
  );
  if (!paragraph) return undefined;
  let found: { node: Node; offset: number } | undefined;
  for (const inline of paragraph.querySelectorAll("[data-start]")) {
    const start = Number(inline.getAttribute("data-start"));
    if (start > place.offset) break;
    const atom = inline.hasAttribute("data-field") || inline.tagName.toLowerCase() === "br";
    const parent = inline.parentNode!;
    const index = [...parent.childNodes].indexOf(inline as ChildNode);
    if (atom) {
      found = place.offset === start ? { node: parent, offset: index } : { node: parent, offset: index + 1 };
      continue;
    }
    const textNode = [...inline.childNodes].find((n) => n.nodeType === Node.TEXT_NODE);
    const chars = [...(textNode?.textContent ?? "")];
    const within = Math.min(place.offset - start, chars.length);
    found = textNode
      ? { node: textNode, offset: chars.slice(0, within).join("").length }
      : { node: parent, offset: index };
  }
  if (found) return found;
  // An empty paragraph, or a caret before its first inline: after any bullet.
  const bullet = paragraph.querySelector(".bullet");
  return { node: paragraph, offset: bullet ? [...paragraph.childNodes].indexOf(bullet) + 1 : 0 };
}
