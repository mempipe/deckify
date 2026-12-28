// How selected text looks, and the engine commands that change it. A
// selection is two places in one text body, as in `text.ts`.

import { length, ordered, type Place, type Selected } from "./text.ts";
import type { Command, TextBody, TextColor, TextFormatting } from "./types.ts";

/** What to set on text. What it leaves out stays as it is. */
export interface TextFormat {
  bold?: boolean;
  italic?: boolean;
  underline?: boolean;
  /** In points. */
  size?: number;
  color?: TextColor;
}

/** How text looks. A property is left out where parts of the text differ. */
export type Look = Partial<TextFormatting>;

/** The places that hold all of a body's text. */
export function whole(body: TextBody): Selected {
  const last = body.paragraphs[body.paragraphs.length - 1];
  return {
    anchor: { paragraph: body.paragraphs[0].id, offset: 0 },
    focus: { paragraph: last.id, offset: length(last.text) },
  };
}

/** The stretch of each paragraph between two places. */
function stretches(body: TextBody, start: Place, end: Place) {
  const { first, last, from, to } = ordered(body, start, end) ?? { first: 0, last: -1, from: 0, to: 0 };
  return body.paragraphs.slice(first, last + 1).map((paragraph, i) => ({
    paragraph,
    start: i === 0 ? from : 0,
    end: first + i === last ? to : length(paragraph.text),
  }));
}

/**
 * How the text between two places looks. At a caret, it is how text typed
 * there would look: as the character before it does, or the first one.
 */
export function look(body: TextBody, start: Place, end: Place): Look | undefined {
  const parts = stretches(body, start, end);
  const caret = parts.length === 1 && parts[0].start === parts[0].end;
  const found: TextFormatting[] = [];
  const between: TextFormatting[] = [];
  for (const { paragraph, start, end } of parts) {
    if (paragraph.formatting) between.push(paragraph.formatting);
    const [from, to] = caret ? [Math.max(0, start - 1), Math.max(1, start)] : [start, end];
    paragraph.inlines.forEach((inline, i) => {
      const next = paragraph.inlines[i + 1]?.start ?? length(paragraph.text);
      if (!inline.formatting || inline.start >= to || next <= from) return;
      const text = caret || inline.kind === "run" || inline.kind === "field";
      (text ? found : between).push(inline.formatting);
    });
  }
  // An empty line or a line break between text does not make it differ.
  const [first, ...rest] = found.length ? found : between;
  if (!first) return undefined;
  const same = <T>(value: (look: TextFormatting) => T): T | undefined => {
    return rest.every((other) => value(other) === value(first)) ? value(first) : undefined;
  };
  return {
    bold: same((look) => look.bold ?? false),
    italic: same((look) => look.italic ?? false),
    underline: same((look) => look.underline ?? false),
    size: same((look) => look.size),
    color: same((look) => look.color),
    theme_color: same((look) => look.theme_color),
    link: same((look) => look.link ?? false),
  };
}

/** The commands that set `format` between two places, the empty lines there included. */
export function formatting(body: TextBody, start: Place, end: Place, format: TextFormat): Command[] {
  return stretches(body, start, end)
    .filter(({ paragraph, start, end }) => start < end || !paragraph.text)
    .map(({ paragraph, start, end }) => ({ type: "format_text", paragraph: paragraph.id, start, end, ...format }));
}

/** How text that looks like `look` would look with `format` set on it. */
export function formatted(look: Look, { color, ...rest }: TextFormat): Look {
  const next = { ...look, ...rest };
  if (!color) return next;
  return "rgb" in color
    ? { ...next, color: color.rgb, theme_color: undefined }
    : { ...next, color: undefined, theme_color: color.theme };
}
