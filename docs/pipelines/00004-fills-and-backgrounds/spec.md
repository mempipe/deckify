# Fills and backgrounds: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-08, approval: the operator approved the intent.
- 2026-12-08, decisions: the operator approved D1 to D5.
- 2026-12-08, geometry: the intent asked, "Shapes other than rectangles are drawn as rectangles, on 21 slides in 11 decks. A filled circle or arrow drawn as a filled rectangle covers more of the slide than its outline did. Should shape geometry, including lines and connectors, be part of this pipeline, or wait for its own?" The operator ruled that shape geometry waits for its own pipeline. The intent's constraints say so.
- 2026-12-09, decisions: the operator approved D6.
- 2026-12-09, done: the operator confirmed the outcome.

## Reading

### D1 — Fills, outlines and backgrounds are read when the deck opens, and only the drawing uses them

The importer reads, beside what it already reads:

- each shape's fill, outline and preset or custom geometry, from its `p:spPr` or `p:grpSpPr`, and whether it is filled with the slide's background (`useBgFill`, D6);
- each shape's theme style references, `p:style/a:fillRef` and `a:lnRef`;
- each slide's, layout's and master's background, `p:cSld/p:bg`, and its `showMasterSp`;
- each theme's fill, line and background fill lists, from `a:fmtScheme`.

They are kept in crate-private types in `fill.rs`. A picture fill keeps the part its relationship names.

- **The inspection does not change.** Nothing is reported, and no command or shared fact is added. The intent keeps editing as it is, and D7 of 00001 binds any pipeline that adds a fact.
- **The colour modifiers that change hue and saturation are now applied** (`hue`, `hueMod`, `hueOff`, `sat`, `satMod`, `satOff`, `lum`), in HSL beside `lumMod` and `lumOff`. Theme gradients use them.

## Where a shape takes its look

### D2 — The order a shape takes its fill and outline in

Nearest first:

1. What the shape's own properties state.
2. For a placeholder, what its layout placeholder states, then its master placeholder. They are found as the frame is found (00001).
3. The shape's theme style reference, from the first of those that has one. The reference names an entry in the theme's fill or line list. The reference's colour replaces the entry's placeholder colour, `phClr`, and the entry's own modifiers apply after the reference's. A fill index of 0 is no fill, and 1001 on name the background fill list.

An outline takes each property, its colour, width and dash, from the nearest source that states it. A fill is taken whole. A shape whose fill is its group's (`a:grpFill`) takes the fill of the group it is in.

- **A shape that states no geometry, here or on its layout or master, has no fill and no outline.**
- **A line or connector has no fill and no outline until geometry is drawn.** That is a connector (`p:cxnSp`), or a shape whose geometry is `line` or a connector preset. Its outline would be drawn as a box.
- **Colours resolve as text colours do (00003 D2),** through the slide's colour map. That holds for the layout's and master's shapes too.

**The evidence, from 2026-12-08.** Probe decks were made from `fixtures/generated/basic.pptx` and rendered to PDF by `scripts/render_compare.py`:

| Rule | What the probe stated | What the PDF showed |
| --- | --- | --- |
| A style reference fills and outlines in its colour | `fillRef` 1 and `lnRef` 2 in accent 2, the line darkened; the theme's second line 4 pt | Orange fill, 4 pt dark orange outline |
| A reference to a theme gradient takes the reference's colour | `fillRef` 2 in accent 1; the theme's second fill a gradient from `phClr` tinted 50% to `phClr` | Light to full accent 1, top to bottom |
| A shape's own outline width is over its reference's | Width 0.5 pt, `lnRef` 2 of 4 pt in accent 6 | A thin accent 6 outline |
| An outline that states no width | A green outline, no width | A thin green outline |
| An outline of no width | Width 0, black | No outline |
| A shape in a group takes the group's fill | The group yellow, the shape `a:grpFill` | Yellow |
| A placeholder takes its layout placeholder's fill and outline | The layout's body placeholder pale blue, with an outline | As stated, on a slide whose placeholder states none |
| A shape with no geometry anywhere is not filled | A title placeholder with a fill; no geometry on it, its layout or its master | No fill |
| An empty placeholder is drawn | An empty subtitle placeholder with a red fill and a geometry | Red |
| The slide's colour map applies to the master's shapes | A master shape in `tx2`; the slide maps `tx2` to `lt2` | Light grey, `lt2` |

The probe decks are made by a script in the session's scratch space, not kept in the repository. The table states what each one held.

### D3 — A slide's background, and the shapes behind it

- **The background is the slide's, else its layout's, else its master's.** A stated fill is drawn as a fill. A reference to the theme's background list (`p:bgRef`) is drawn as D2 draws a fill reference. A slide whose sources state none stays white.
- **The master's own shapes are drawn first, then the layout's, then the slide's.** The layout's and master's placeholders are not drawn: they show only through the slide's.
- **`showMasterSp="0"` on a slide hides the layout's and the master's shapes.** On a layout it hides the master's.
- **The layout's and master's shapes are not outlined at their frames.** The dashed frame marks the slide's own shapes, which the engine can edit.

**The evidence, from the same probe:**

| Rule | What the probe stated | What the PDF showed |
| --- | --- | --- |
| A slide's own background | A pale yellow fill | Pale yellow |
| A background reference with modifiers | `bgRef` 1001 in accent 2, lightened | Pale orange |
| A layout hides the master's shapes | The title layout states `showMasterSp="0"` | The layout's shape and no master shape |
| A slide hides both | The second slide states `showMasterSp="0"` | Neither |
| Both show otherwise | A master shape and a layout shape | Both, behind the slide's text |

### D6 — A shape can be filled with the slide's background

A shape that states `useBgFill="1"` shows the slide's background, as D3 finds it, through its frame:

- **A fill the shape states is over the background.** The background is over the shape's theme style reference.
- **The background lines up with the slide, not the shape.** A gradient runs on across the shape unbroken.
- **A slide whose sources state no background shows white,** over whatever lies under the shape.

**The evidence, from 2026-12-09.** Two probe decks were made from `fixtures/generated/basic.pptx` and rendered to PDF by `scripts/render_compare.py`, with one fixture:

| Rule | What the deck stated | What the PDF showed |
| --- | --- | --- |
| The shape's own fill wins | A yellow slide background; a shape with `useBgFill="1"` and its own red fill | Red |
| The background wins over the reference | Slide 5 of `zenodo-21982463-smartart.pptx`: a rectangle over the slide with `useBgFill="1"` and a fill reference in accent 1, which is orange | The slide's white background |
| The background lines up with the slide | A red to blue background, left to right; a shape with `useBgFill="1"` over the right half | One unbroken gradient |
| No background shows white | No background on the slide, layout or master; a shape with `useBgFill="1"` over a green box | White over the green |

The gradient alone cannot tell a shape that shows the background from one that shows nothing. The white over the green shows that such a shape paints.

The probe decks are made by a script in the session's scratch space, not kept in the repository. The table states what each one held.

## Drawing

### D4 — How a fill and an outline are drawn

The fill is a rectangle at the shape's frame, drawn before the shape's picture or text. The outline is drawn after the picture and before the text.

| Fill | Drawn as |
| --- | --- |
| Solid | The colour, with its opacity |
| Linear gradient | An SVG `linearGradient` at the stated angle, across the shape's box from corner to corner. The stops are blended in linear light |
| Path gradient | An SVG `radialGradient`: a circle in points, from the centre `a:fillToRect` gives to the farthest corner |
| Pattern | One colour: the foreground and background mixed by the share the foreground covers. A `pct` preset gives that share; any other preset is taken as half |
| Picture | The picture, stretched to the frame |

- **Gradient stops are blended in linear light.** The browser blends sRGB values, so eight stops are added between each pair. In the probe, a red to blue gradient was #bd2cbb halfway in the PDF. Linear light gives #bc00bc there, and blending sRGB values gives #800080.
- **The PDF's gradients are not fully explained.** In a second probe, a red to blue gradient had a green of about 44 all along it, even at its ends. At a quarter of the way it was #ef296a, where linear light gives #e10089. Whether that comes from how the stops are blended or from the PDF's colours is not known. No fixture slide draws a gradient.
- **A path gradient is a circle, not an ellipse.** Colours sampled across the probe's wide shape fit a circle reaching the corners, not an ellipse reaching the sides.
- **An outline is centred on the frame's edge.** It is its width, 0.75 pt where none is stated, and nothing at a width of 0. A preset dash is drawn as multiples of the width. A gradient outline is drawn in its first stop's colour, and a pattern outline in its foreground.
- **Shapes keep their rectangles** (set by the operator).

### D5 — What still waits

Each item is low in the fixtures or outside the intent's scope:

- **Shape geometry,** including lines, connectors and arrowheads (set by the operator).
- **Pattern fills are not drawn as patterns.** One slide in the fixtures states one.
- **A picture fill's tiling, cropping and transparency,** and a gradient's `a:tileRect` and `rotWithShape`. A linear gradient's angle is always taken as scaled with the shape.
- **An outline's compound lines, joins, caps and alignment.**
- **Table cell fills and table styles,** with the table text 00003 left out.
- **Effects:** shadow, glow, reflection and 3-D.

## What still differs in fills, outlines and backgrounds

From every fixture looked at on 2026-12-08 after this build: 24 decks with slides, each rendered to a PDF with as many pages as the engine drew. Fills, outlines, backgrounds and the layout's and master's shapes agreed with the PDFs apart from what the table lists. The seven slides on which 00003 left light text invisible now show it on its fill or panel. What still differs, most visible first:

| Difference | Slides | Decks | Cause |
| --- | --- | --- | --- |
| Tables have no fills | 21 | 8 | Table styles and cell fills, outside this intent |
| A filled or outlined shape that is not a rectangle, such as an arrow, a circle or a bracket, is drawn as a rectangle | 16 | 9 | Shape geometry, set by the operator to wait |
| Lines and connectors are missing | 14 | 9 | Shape geometry, set by the operator to wait |
| A rotated shape's fill and outline are drawn upright | 6 | 4 | Rotation, outside this intent |
| Shadows and 3-D effects are missing | 17 | 4 | Effects, outside this intent. Most are faint |
| A recoloured picture keeps its colours | 1 | 1 | A greyscale picture on a layout of `opc-PB001-Input1.pptx` (D5) |
| A pattern is one flat colour | 1 | 1 | D5 |

The slides were counted by searching each slide part's XML for shapes that state a fill or an outline, as in 00002. A shape counts as filled when it states a fill other than none, or a fill reference above 0, and as outlined when it states an outline other than none, or a line reference above 0. Lines and connectors are counted only in their own row. The differences in text that 00003 lists still hold.
