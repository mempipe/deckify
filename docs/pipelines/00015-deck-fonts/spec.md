# Deck fonts: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-25, the request: the application using deckify supplies the list of fonts, each by its address. An open alternative stands in for a font such as Calibri, and the system's own font is used where there is one.
- 2026-12-28, approval: the operator approved the intent.

## Decisions

### D1 — The drawing asks for the deck's font, then the host's alternative

Proposed: awaiting operator approval.

The engine writes `font-family:"Calibri",sans-serif`. The editor changes that to `font-family:"Calibri",deckify-font-x7k2,sans-serif` before it shows the drawing, and registers the host's file under the name `deckify-font-x7k2`. The browser then does the choosing. It takes Calibri where it has it, and it loads the file only when some text falls through to it.

- **The engine does not change.** `deckify render`, the inspection, the shared state and an exported deck are as they were.
- **The name is the editor's own.** The host's page may ask for Calibri itself, and its text is drawn as before. Two editors on one page may have different lists. The end of the name is random, because the page may hold two copies of the package, each bundled on its own, and they share the page's fonts.
- **Only a font a deck names is covered.** Text for which the deck names no font is still drawn in Arial, as [00003](../00003-text-formatting/spec.md) records.

**Why not register the file as "Calibri".** A registered font covers the system's font of the same name. Naming the system's font first inside it, with `local()`, does not repair that when the host gives only a regular file. In a trial on 2026-12-25, bold text then lost the installed bold and was drawn 248 px wide in place of 288. It would also change the host page's own text.

### D2 — A host gives fonts through the `fonts` property

Proposed: awaiting operator approval.

`DeckEditor` takes `fonts`, a list of `{ family, url, weight, style, unicodeRange }`. Only `family` and `url` are required. The last three are CSS's own `@font-face` descriptors, passed through. `unicodeRange` is there because open fonts are often published as one file for each script, and it lets the browser fetch only the scripts a deck uses.

The same work is in the `fonts` module, for a host that builds its own interface on the modules.

A file that cannot be used leaves the text in the fallback, and the browser's console says why. Text shows in the fallback while a file loads.

**Why not a built-in table, as docxify has.** docxify always draws Calibri as Carlito, because it measures text itself and needs the same widths on every machine. Here the browser lays out the text and the operator asked for the system's font first.

### D3 — The slide list draws each slide in the page, in a shadow root

Proposed: awaiting operator approval.

Overturns: 00011 D6

00011 D6 shows each slide in the list as an image, because two drawings on one page would share the IDs of their fills and clip paths. An image cannot use the page's fonts, so the list would show other line breaks than the slide being edited.

Each slide in the list is now drawn in its own shadow root. IDs in a shadow root are its own, so D6's reason still holds and is met. The page's fonts reach inside. The drawing is inert: it takes no clicks, focus or selection, and assistive technology hears one label, as it did for the image.

**Why not embed the fonts in the images.** An image can use a font embedded in it as data. Every image would then carry its own copy of every font. In a trial on 2026-12-25, redrawing the 22 slides of `zenodo-15563088-lesson-with-math.pptx` took about 68 ms with four fonts embedded, 18 ms as images with none, and 3 ms in shadow roots. Those times leave out painting.
