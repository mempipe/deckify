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

export interface DeckFonts {
  /** A slide's drawing, with each alternative named after the font it stands for. */
  draw(svg: string): string;
  /** Adds the files to the page, and returns what takes them off. Nothing is fetched until text needs it. */
  add(): () => void;
}

/** A host's fonts, to name in drawings and to add to the page. */
export function deckFonts(fonts: readonly DeckFont[]): DeckFonts {
  // The system's font of the same name must stay in reach, and the host's own
  // text must not change, so each family has a name nothing else uses. It is
  // random because another copy of this module may have fonts on the page.
  const names = new Map<string, string>();
  for (const { family } of fonts) {
    const key = family.toLowerCase();
    if (!names.has(key)) names.set(key, `deckify-font-${Math.random().toString(36).slice(2)}`);
  }
  return {
    draw: (svg) => nameFonts(svg, names),
    add() {
      const faces = fonts.map(({ family, url, weight, style, unicodeRange }) => {
        const face = new FontFace(names.get(family.toLowerCase())!, `url(${JSON.stringify(url)})`, {
          weight: String(weight ?? 400),
          style: style ?? "normal",
          unicodeRange: unicodeRange ?? "U+0-10FFFF",
          display: "swap",
        });
        // The browser reports a file it cannot fetch, but not a weight or a style it cannot read.
        face.loaded.catch((error) => console.error(`A font file for ${family} cannot be used.`, error));
        document.fonts.add(face);
        return face;
      });
      return () => {
        for (const face of faces) document.fonts.delete(face);
      };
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
