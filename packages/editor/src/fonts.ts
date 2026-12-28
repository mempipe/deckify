// Fonts a host supplies for the ones a deck names. The browser uses the deck's
// own font where it has it, and loads the host's file only where it does not.

/** A font file that stands in for a font a deck names. */
export interface DeckFont {
  /** The font's name in the deck, such as `Calibri`. */
  family: string;
  /** The file's address: one the page can load, or a `blob:` or `data:` address. */
  url: string;
  /** The CSS `font-weight` the file holds. 400 when left out. */
  weight?: number | string;
  /** The CSS `font-style` the file holds. `normal` when left out. */
  style?: string;
  /** The characters the file holds, as a CSS `unicode-range`. Every character when left out. */
  unicodeRange?: string;
}

export interface AddedFonts {
  /** A slide's drawing, with each alternative named after the font it stands for. */
  draw(svg: string): string;
  /** Takes the fonts off the page. */
  remove(): void;
}

let added = 0;

/** Adds a host's fonts to the page. Nothing is fetched until text needs it. */
export function addFonts(fonts: readonly DeckFont[]): AddedFonts {
  // The system's font of the same name must stay in reach, and the host's own
  // text must not change, so each family is added under a name nothing else uses.
  const names = new Map<string, string>();
  const faces = fonts.map(({ family, url, weight, style, unicodeRange }) => {
    const key = family.toLowerCase();
    let name = names.get(key);
    if (!name) {
      added += 1;
      name = `deckify-font-${added}`;
      names.set(key, name);
    }
    const face = new FontFace(name, `url(${JSON.stringify(url)})`, {
      weight: String(weight ?? 400),
      style: style ?? "normal",
      unicodeRange: unicodeRange ?? "U+0-10FFFF",
      display: "swap",
    });
    document.fonts.add(face);
    return face;
  });
  return {
    draw: (svg) => nameFonts(svg, names),
    remove() {
      for (const face of faces) document.fonts.delete(face);
    },
  };
}

/** Names each alternative in a drawing. `names` gives it by the lowercase name of the font it stands for. */
export function nameFonts(svg: string, names: ReadonlyMap<string, string>): string {
  if (!names.size) return svg;
  // Only within a style attribute: a slide's text may read like one.
  return svg.replace(/ style="[^"]*"/g, (style) =>
    style.replace(/font-family:&quot;(.*?)&quot;/, (stated, face: string) => {
      const family = face.replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&");
      const name = names.get(family.toLowerCase());
      return name ? `${stated},${name}` : stated;
    }),
  );
}
