# Slide render: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-07, first step: draw a wireframe of each slide from what the engine already reads, through the command line, so it can be looked at beside a rendering of the same deck and what it leaves out found.
- 2026-12-07, text: the browser lays out the text. The engine does not measure fonts or break lines.
- 2026-12-07, approval: the operator asked for the build to start, which approved the intent.
- 2026-12-07, decisions: the operator approved D1 to D4.
- 2026-12-09, done: the operator confirmed the outcome.

## The drawing

### D1 — The engine draws the deck it reads, as SVG

`deckify_engine::render(base, deck)` returns one SVG for each slide the deck shows, in order. `Replica::render` draws the replica's deck, and `deckify render <deck> --out <directory>` writes `slide-1.svg`, `slide-2.svg` and so on. It prints each slide's ID beside its file.

- **It draws the read deck,** not the file. A moved shape or typed text is drawn as edited. The base is passed only for picture bytes.
- **It is in the engine crate.** The replica and the command line call it, and so can WebAssembly bindings later. Drawing in the command line would leave those without it.
- **SVG units are points.** The page is the slide size in points, so a size in points from the file can be used as it is when text sizes are read. A deck that states no slide size is drawn at 4:3, ten inches wide.
- **Text is HTML inside the SVG,** in a `foreignObject` the size of the shape. The browser wraps it to the shape's width. This is the operator's choice. A browser shows the file; a tool that draws SVG without HTML does not show the text.
- **Every shape is a `g` with `data-shape` set to its node ID,** so a test or a page can find what a node drew.

### D2 — What the wireframe draws

| What | Drawn as |
| --- | --- |
| A shape, connector, picture, table or graphic with a frame | A thin dashed outline at its frame |
| A text body | Its paragraphs, one block each, 18 px, inset 7.2 px left and right and 3.6 px top and bottom |
| A table | An HTML table filling its frame, with each cell's paragraphs |
| A picture in PNG, JPEG, GIF, SVG, WebP or BMP | The image, stretched to its frame |
| Another picture | A label `picture: <content type>` |
| A chart, SmartArt or embedded object | A label from its graphic's URI: `chart`, `diagram`, `ole` |
| A group | Its shapes, placed through its child space (D3) |
| A shape with no frame, and opaque markup | Nothing |

- **The insets are the default insets of `a:bodyPr`,** 0.1 and 0.05 inches. 18 px is a stand-in, since the engine reads no text size.
- **Nothing from the layout or the master is drawn,** apart from a placeholder's inherited frame, which the inspection already reports. Drawing their shapes needs the rules for which ones a slide shows, which is the next step's work.
- **Rotation and flips are not read,** so a rotated shape is drawn unrotated.

### D3 — The inspection reports a group's child space

A group's shapes are placed in the group's child space, which the inspection already said, without giving the space. A group now has `child_space`, the rectangle from its `a:chOff` and `a:chExt`. The group's frame shows that rectangle on the slide. A shape's place on the slide is the group's offset plus its offset from the child space's corner, scaled by the frame's size over the child space's size. Nested groups apply in turn.

- The field is added to `deckify-engine.inspect/1`. Nothing that read the inspection before changes.
- A group that states no child space is drawn as if its child space were its frame.
- A child space with no width or height keeps the scale of the space around it, since nothing can be placed in it.

## Comparing drawings

### D4 — PowerPoint's images come from a PDF it saves

`scripts/render_compare.py` writes, for each deck, the engine's SVGs and PowerPoint's image of each slide, and an `index.html` that shows them side by side. It needs macOS, PowerPoint and `pdftoppm` from Poppler. It is run by hand, like `scripts/powerpoint_check.py`, and is not part of `moon check --all`.

- **PowerPoint saves the deck as a PDF,** and `pdftoppm` turns each page into a PNG at 72 pixels per inch, one pixel a point.
- **PowerPoint's own image exports write nothing.** On 2026-12-07, `save as PNG` and `save as JPG` through AppleScript returned without an error and wrote no file, for a path with or without an extension, and into a folder that already existed. `save as PDF` and `save as Open XML presentation` wrote their files.
- **`out` is a word in PowerPoint's AppleScript dictionary.** A script variable named `out` is read as PowerPoint's constant inside a `tell` block, and a save to it fails or writes nothing. The script names its variables `source` and `target`.
- **A deck fails** when PowerPoint does not save it, or when the PDF has a different number of pages than the deck has slides. PowerPoint leaves hidden slides out of a PDF. A deck with no slides is skipped.

**Result on 2026-12-07:** the 24 fixtures with slides, 102 slides, all saved by PowerPoint with as many pages as the engine has slides. On a second run over every fixture, PowerPoint did not answer the save of `opc-CU019-Chart-Embedded-Xlsx-41.pptx` within the time limit; run alone straight after, it saved in two seconds. Why is not known. The script restarts PowerPoint after such a failure and goes on. In the ten decks looked at, every outline starts where the rendered PDF shows its shape. What is left out is how things look, below.

### What the wireframe leaves out, most visible first

Counted over the 111 slide parts of the 25 fixtures, by what each slide states itself. What a slide takes from its layout and master is not in the counts, and it adds to the first two rows: every title and body placeholder takes its size, font, colour and bullets from there.

| What the wireframe misses | Slides | Decks | What it looks like |
| --- | --- | --- | --- |
| Text size, font, bold, italic and colour | 55 sized, 46 coloured, 40 bold or italic | 16 | Every text is 18 px. Small text wraps and overflows its shape; titles are small |
| Paragraph alignment, bullets, numbering, spacing | 55 aligned, 11 with bullets | 14 | Centred titles are drawn left; bullets are missing |
| Shape fill and outline, and theme style references | 44 filled, 41 outlined, 18 by style | 14 | Coloured boxes, banners and table headers are blank outlines |
| Shape geometry other than a rectangle, and lines | 21 preset, 2 custom | 11 | Rounded boxes, circles, clouds and arrows are rectangles; a connector with no height or width is invisible |
| Text autofit and vertical anchoring | 47 autofit, 19 anchored | 11 | Text that the file asks to shrink to fit overflows; middle-anchored text sits at the top |
| Table styles, column widths and merged cells | 21 with tables, 9 with merged cells | 8 | Tables have no fills; the browser sizes the columns; merged cells shift a row |
| Effects: shadow, glow, 3-D | 20 | 6 | Missing |
| Rotation and flips | 15 | 9 | Rotated text and shapes are drawn upright |
| Slide backgrounds, and the layout's and master's own shapes | 8 with a background | 3 | Coloured panels and decorations behind the slide are missing |
| Charts, SmartArt, embedded objects, ink | 8, 4, 1, 3 | 2, 1, 1, 1 | Labelled outlines |
| Pictures in EMF, WMF, HD Photo or TIFF | 9 | 3 | Labelled outlines |
| Picture cropping | 7 | 1 | Not seen in the decks looked at; the cropped pictures are EMF |

The counts were made by searching each slide part's XML for the element or attribute named in the row. They say how often a feature is stated, not how much of a slide it covers. Where a row joins several features, its deck count is the largest of theirs.
