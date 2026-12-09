# Shape geometry: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-09, approval: the operator approved the intent.
- 2026-12-09, presets: the intent asked, "The format defines 187 preset shapes, and the fixtures use 13 of them besides the rectangle. Should every preset be drawn, or only those the fixtures use, with the rest still drawn as rectangles?" The operator ruled that every preset is drawn, from the standard's own preset definitions, once their license is checked to allow it. If it does not, only the fixtures' presets are drawn, and the rest stay rectangles.

## Geometry

### D1 — Geometry comes from the standard's own preset definitions

Proposed: awaiting operator approval.

`crates/deckify-engine/presets/presetShapeDefinitions.xml` is copied unchanged from ECMA-376 Part 1, 5th edition. `presets/ECMA-COPYRIGHT.md` beside it records:

- where it came from;
- the archive's SHA-256;
- Ecma's copyright notice and license.

Clause (iv) of the license allows works that implement the specification in conforming products, "e.g. by copy and paste wholly or partly", when the notice and license are kept with them. The operator's preset ruling asked for that check.

- **A preset is evaluated from its definition at the size the shape is drawn.** The definition gives the shape's adjust values, guides, text box and paths. Adjust values the shape states in its `a:avLst` replace the definition's.
- **A shape in a group that stretches it unevenly is evaluated at its stretched size,** not at its size in the group's own units. A rounded rectangle's corners stay round, for example.
- **An arc's angles are in its path's own space.** A path that states its own width and height is stretched to the frame, and its arcs are stretched with it. A cloud keeps its outline at any shape of frame.
- **An `a:custGeom` is read and evaluated in the same way.** A guide that comes to no number, such as one divided by 0 or one stated as `NaN`, is taken as 0.
- **A shape's geometry is taken from the first of these that states one:** the shape, then its layout placeholder, then its master placeholder. Fill and outline are taken the same way (00004).
- **A rectangle is drawn as a rectangle,** as 00004 drew it. A preset name the definitions do not hold is drawn as a rectangle too.
- **The geometry is kept in the crate-private `Look`,** beside the fill and outline. No shared fact or command changes, so 00001 D7 is kept.

### D2 — The fill shows through the paths a geometry fills, and the outline strokes the paths it strokes

Proposed: awaiting operator approval.

- **The fill is clipped to the union of the filled paths.** The clip uses the even-odd rule, so a donut's hole stays empty. A picture is clipped the same way.
- **The fill covers both the frame and everything the filled paths reach.** For example, a callout's pointer below its frame is filled, and a gradient spans the pointer too.
- **The outline strokes each path that the definition does not mark `stroke="false"`.**
- **A shaded path is painted over the fill.** These are paths marked `lighten`, `lightenLess`, `darken` or `darkenLess`, such as a cylinder's top or a cube's sides. They are painted white or black at 40% or 20% opacity. A shape with no fill is not shaded.

**The evidence, from 2026-12-09.** A probe deck was made from `fixtures/generated/basic.pptx`. PowerPoint rendered it to PDF through `scripts/render_compare.py`, at 288 pixels an inch. The engine's drawing was rasterised in headless Chrome at four pixels a point.

| What the deck stated | What the PDF showed | Drawn |
| --- | --- | --- |
| 16 presets and one custom path, each filled and outlined | Each in its outline | The same outlines |
| `wedgeRectCallout`, with its pointer 150% of the height below the middle, and a gradient from white to red top to bottom | The pointer filled, red at its tip | The same |
| `can` and `cube` | The can's top lighter; the cube's top lighter and its side darker | The same, to the eye |

A third probe deck held shapes in a group that drew its children half as wide as they state, and clouds at 2:1 and 1:2:

| What the deck stated | What the PDF showed | Drawn |
| --- | --- | --- |
| `roundRect` with `adj` 50000, 2:1 in the group's units, drawn square | A circle | A circle |
| `cloud`, 2:1 in the group's units, drawn square | A square cloud | The same |
| `cloud` at 2:1 and at 1:2, and `cloudCallout` at 2.5:1 | Each cloud whole, its inner arcs inside its body | The same. Before the arcs were found in their path's space, the body was drawn too narrow and its inner arcs fell outside it |

The probe decks are made by scripts in the session's scratch space, not kept in the repository. The tables state what they held.

### D3 — Lines and connectors are drawn, with their arrowheads

Proposed: awaiting operator approval.

Lines and connectors were not drawn before this build. They are now drawn as their geometry's paths, with the arrowheads `a:headEnd` and `a:tailEnd` state.

- **A head's width and length are 2, 3 or 5 times the line's width,** for `sm`, `med` and `lg`. A line thinner than 2 points is sized as if it were 2 points wide.
- **The head's point is at the line's end.** The head start is at the first point of the first stroked path, and the tail end at the last point of the last stroked path.
- **A head points along the path's last segment,** or along a curve's last control point.
- **A line stops inside a pointed head,** so its square end does not show past the point:
  - a quarter of the way into a triangle;
  - at a stealth head's notch;
  - at an open arrow's point.
- **An end of type `none` hides the head the line would otherwise take** from its style or placeholder.
- **The kinds are:**
  - triangle, stealth, diamond and oval, filled;
  - arrow, stroked with round ends at the line's width.

**The evidence, from 2026-12-09.** A second probe deck held lines at eight widths, from 0.25 to 4 points. Each had a medium, small or large triangle, or a medium open arrow. The PDF's heads were measured in points:

| Head | Width of line | Length and width of head |
| --- | --- | --- |
| Triangle, medium | 0.25 to 2 | 6 and 6 |
| Triangle, medium | 2.5, 3, 4 | 7.5, 9, 12 |
| Triangle, small | 0.25 to 2 | 4 and 4 |
| Triangle, small | 3, 4 | 5.75, 7.75 |
| Triangle, large | 0.25 to 2 | 10 and 10 |
| Triangle, large | 3, 4 | 15, 20 |
| Open arrow, medium | 0.25, 1, 2, 4 | 6.25, 7.25, 8.75, 17.75 long |

The open arrow is the triangle's size plus its stroke. The drawing adds the stroke's round ends, so its arms are up to half a line width shorter than in the PDF.

## Rotation and flips

### D4 — A shape turns about its middle, and a flip mirrors its outline but not its text

Proposed: awaiting operator approval.

- **`rot` turns the shape about its frame's middle,** clockwise, with its text.
- **A flip mirrors the outline, fill and picture about the frame's middle.** `flipH` mirrors across and `flipV` mirrors down. The text box is mirrored with them. For example, a triangle flipped down has its text box in its upper half.
- **Flipped text is never mirrored.** A shape flipped down, alone or with `flipH`, turns its text upside down.
- **A group's turn and flips apply to everything in it, and its text follows the same rule.** A group flipped across mirrors its shapes, but their text reads as before. A group flipped down turns their text upside down. A shape flipped down in a group flipped down shows its text upright.
- **An edit moves or resizes the frame, and the shape turns about the new middle.** Its geometry is drawn at the new size.

**The evidence, from the same probe deck as D2.** It held shapes with text:

| What the deck stated | What the PDF showed | Drawn |
| --- | --- | --- |
| A rectangle turned 30° | Turned, text with it | The same |
| A right arrow flipped across | Pointing left, text readable | The same |
| A triangle flipped down, and one flipped both ways | Pointing down, text upside down near the top | The same |
| A right arrow turned 90° and flipped across | Pointing up, text turned 90° | The same |
| A right arrow turned 45° and flipped down | Pointing down and right, text turned 225° | The same |
| A callout turned 200°, and one flipped across | Turned, and mirrored | The same |
| A group turned 20°, holding a rectangle and an arrow | Both turned about the group's middle | The same |
| A group flipped across, holding a rectangle with left-aligned text (third probe) | The rectangle moved to the group's other side, its text reading left to right | The same |
| A group flipped down, holding the same | Its text upside down | The same |
| A group flipped down, holding a rectangle flipped down | Its text upright | The same |

## Text

### D5 — Text sits in its geometry's text box

Proposed: awaiting operator approval.

A shape that is not a rectangle places its text in the text box its definition's `a:rect` gives. A definition that states none uses the frame. 00005 then insets and anchors the text in that box. For example, an ellipse's text sits in the rectangle whose corners lie on the ellipse at 45°.

## What waits

### D6 — What this build does not draw

Proposed: awaiting operator approval.

- **Shadows, glow, reflection and 3-D,** as the intent sets out. So do vertical text and tables (#10).
- **The lighting of a shaded path is approximated.** D2's overlays match the eye in the probe. The PDF's exact colours were not measured.
- **A picture in a shape that reaches past its frame** is stretched to the frame, not to everything the paths reach. No fixture or probe showed one.
- **An arrowhead at the end of an arc** points along the arc's chord, not its tangent. No fixture ends a line in an arc.
- **A shape that shows the slide's background through it** (`useBgFill`) shows it turned and mirrored with the shape. No probe checked whether a PDF shows it upright.

## What still differs in shapes

The fixtures were looked at again on 2026-12-09, after this build. `scripts/render_compare.py` compared 24 decks with slides, and none failed. The 23 slides that state a preset other than a rectangle, a custom geometry, a turn or a flip were looked at beside their PDF pages. Their outlines, lines, arrowheads, turns and flips agree with the PDFs to the eye. That includes:

- the flowchart's connectors;
- the bottles and arrows of `zenodo-7364738-fills-and-3d.pptx`;
- the custom curves of `zenodo-23193177-svg-guide.pptx`;
- the turned arrows of `zenodo-15563088-lesson-with-math.pptx`.

The cloud callouts of `zenodo-19727840-ink.pptx` slide 4 were drawn too narrow, with their inner arcs outside them, until D1's arcs were found in their path's own space. They were looked at again after that fix. What still differs, most visible first:

| Difference | Slides | Decks | Cause |
| --- | --- | --- | --- |
| Text in a shape's text box wraps at other places | Most slides with text in a shape | | Fonts the browser lacks (00003 D4, #13). A geometry's text box is often narrow, so text wraps more and spills out. Examples are the cloud callouts of `zenodo-19727840-ink.pptx` slide 4 |
| Shadows are not drawn | 16 slides state `a:outerShdw` | 5 | Out of the intent's scope (D6). Seen on the cards and banners of `zenodo-23193177-svg-guide.pptx` |
| Open arrowheads are a little shorter | 2 | 2 | D3: by up to half the line's width |

The slides were counted by searching each slide's XML. The rows 00003, 00004 and 00005 list still hold, apart from the 00004 rows on shapes drawn as rectangles and lines not drawn.
