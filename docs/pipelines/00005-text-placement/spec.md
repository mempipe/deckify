# Text placement: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-09, approval: the operator approved the intent.

## Reading

### D1 — A body's placement is read when the deck opens, attribute by attribute

Proposed: awaiting operator approval.

The importer reads, from each text body's `a:bodyPr`:

- its anchor, `anchor` of `t`, `ctr` or `b`;
- its insets, `lIns`, `tIns`, `rIns` and `bIns`;
- whether it wraps, `wrap`;
- how it shrinks: `a:normAutofit` with its `fontScale` and `lnSpcReduction`. `a:noAutofit` and `a:spAutoFit` state that it does not shrink.

They are kept in the crate-private `Placement` in `style.rs`. A shape that has no text body yet takes nothing from itself.

- **Each attribute is taken from the nearest body that states it:** the slide's shape, then its layout placeholder, then its master placeholder. The placeholders are found as the frame is found (00001). An attribute none of them states takes the default: top, 0.1 inch left and right and 0.05 inch top and bottom, wrapping, and no shrinking.
- **The inspection does not change.** Nothing is reported, and no command or shared fact is added. The intent keeps editing as it is, and D7 of 00001 binds any pipeline that adds a fact.

**The evidence, from 2026-12-09.** A probe deck was made from `fixtures/generated/basic.pptx` and rendered to PDF by `scripts/render_compare.py`. The master's title stated `anchor="b"` and its body `lIns="914400"`. The title slide's layout stated neither.

| Rule | What the deck stated | What the PDF showed |
| --- | --- | --- |
| An anchor passes through a layout that states none | The master's title anchored at the bottom; the layout's and slide's titles state no anchor | The slide's title at the bottom of its shape |
| An inset passes through in the same way | The master's body inset an inch on the left; the subtitle and its layout state no inset | The subtitle an inch from its shape's left edge |

The probe's content layout also centred its body over the master's inset. No slide of the probe drew that placeholder, so a layout's anchor over a master's inset was not seen. Reading each attribute on its own is assumed there too.

The probe deck is made by a script in the session's scratch space, not kept in the repository. The tables state what it held.

## Drawing

### D2 — Text sits at its anchor, and overflows as its anchor leaves room

Proposed: awaiting operator approval.

A text body is drawn as a column of paragraphs that fills its shape. A top anchor puts the paragraphs at the top, a middle anchor in the middle, and a bottom anchor at the bottom.

- **Text taller than its shape overflows on the side its anchor leaves open.** Top-anchored text overflows downwards. Middle-anchored text overflows both ways, evenly. Bottom-anchored text overflows upwards.
- **The drawing does not clip text to its shape,** as before.

**The evidence, from the same probe.** Each box held two or four 18 pt paragraphs:

| Rule | What the deck stated | What the PDF showed |
| --- | --- | --- |
| Top | `anchor="t"` | Text at the top |
| Middle | `anchor="ctr"` | Text centred, with equal space above and below |
| Bottom | `anchor="b"` | Text at the bottom |
| Middle overflow | `anchor="ctr"`, four paragraphs in a box two lines high | Text out of the box by the same amount above and below |
| Bottom overflow | `anchor="b"`, the same text | Text out of the top of the box, its last line at the bottom |

### D3 — Insets move the text in from its shape's edges

Proposed: awaiting operator approval.

The text is inset from each edge of its shape by D1's inset for that edge. The anchor places the text inside the inset box.

| Rule | What the deck stated | What the PDF showed |
| --- | --- | --- |
| No insets | All four 0, `anchor="ctr"` | Text against the box's left edge, centred top to bottom |
| Stated insets | `lIns` half an inch, `tIns` a quarter inch, right and bottom 0 | Text half an inch from the left and a quarter inch from the top |
| The default | No insets stated | Text 0.1 inch from the left and 0.05 inch from the top |

### D4 — Text that does not wrap overflows on the side its alignment leaves open

Proposed: awaiting operator approval.

With `wrap="none"`, each line is as long as its text. A line longer than its shape overflows:

- both ways, evenly, for centred text;
- to the left for right-aligned text;
- to the right otherwise. Left-aligned and justified lines were not in the probe.

| Rule | What the deck stated | What the PDF showed |
| --- | --- | --- |
| Centred | `wrap="none"`, a centred line longer than its box | One line out of both sides of the box by the same amount |
| Right-aligned | The same, right-aligned | One line ending at the box's right edge and out of its left |

### D5 — Text that shrinks is drawn at the scale and spacing it states

Proposed: awaiting operator approval.

`a:normAutofit` states how much smaller the text is drawn. The drawing uses what it states and does not measure the text:

- **`fontScale` multiplies the size of every run,** and of the paragraph's own size, which sets the height of an empty line.
- **`lnSpcReduction` reduces line spacing stated as a percentage.** It is subtracted from the percentage. Line spacing that states none is taken as 100%. Spacing stated in points is not reduced, and neither is the space before or after a paragraph.
- **`a:normAutofit` with neither attribute draws the text at full size.** D7 lists what that leaves.

**The evidence, from the same probe.** Each box held three 24 pt paragraphs, each with 12 pt before it. The pitch is the distance between one paragraph's baseline and the next one's, measured in the PDF in points:

| Box | Spacing | Shrinking | Pitch in the PDF | Pitch drawn |
| --- | --- | --- | --- | --- |
| Control | 100% | None | 41 | 41 |
| Reduce | 100% | `lnSpcReduction` 20% | 35 | 35 |
| Scale | 100% | `fontScale` 50% | 27 | 26.5 |
| Both | 100% | Both | 23.5 | 23.5 |
| Points | 36 pt | `lnSpcReduction` 20% | 48 | 48 |

The reduced boxes lost 0.2 of a 24 pt line, so the reduction applies to the line and not the space before. The box in points kept its 36 pt line and 12 pt before. Subtracting the reduction from a percentage, rather than multiplying it, is assumed: the probe stated only 100%, where the two agree.

## What waits

### D6 — Placement the intent leaves out

Proposed: awaiting operator approval.

Each item is outside the intent's scope, or is not seen in the fixtures:

- **Vertical and rotated text,** `vert` and `rot` on the body, and text in columns, `numCol` (set by the operator in the intent).
- **`anchorCtr`,** which centres the text's column across the shape.
- **`a:spAutoFit`,** which grows the shape to fit its text. The shape is drawn at its stated size.
- **Table cell text** (set by the operator in the intent).

### D7 — The drawing does not shrink text to fit by itself

Proposed: awaiting operator approval.

A body that states `a:normAutofit` with no scale is drawn at full size. On `zenodo-19727840-ink.pptx` slide 2, such a body's text overflows its shape, and the PDF draws it smaller. In the probe, a body whose stated scale let its text fit kept that scale.

Fitting text needs the text's height, so it needs the text measured in its fonts. The drawing leaves layout to the browser and measures nothing. The text overflows instead, as it did before this build. The intent asks for text drawn at the size and spacing it states, and this decision keeps to that.

## What still differs in text placement

From every fixture looked at on 2026-12-09 after this build: 24 decks with slides, each rendered to a PDF with as many pages as the engine drew. Titles and other text now sit at the top, middle or bottom of their shapes as in the PDFs, inset as there. That includes the titles of `python-pptx.pptx`, `zenodo-5118798-google-slides.pptx` and `zenodo-4443968-many-layouts.pptx`. Two rows of the 00003 list are no longer true: text sitting at the top of its shape, and text that states a scale overflowing. What still differs, most visible first:

| Difference | Slides | Decks | Cause |
| --- | --- | --- | --- |
| Text that overflows a body asking to shrink is not drawn smaller | Seen on `zenodo-19727840-ink.pptx` slide 2. 43 slides in 6 decks state `a:normAutofit` without a scale; most fit | 6 | D7 |
| An empty last line is drawn at the paragraph's size, not the size its end states | 1 | 1 | `zenodo-19727840-ink.pptx` slide 1: a title ends with two breaks and a 29 pt end, and the line is drawn at the title's 60 pt. The bottom-anchored title sits higher than in the PDF. How a break's line is sized is 00003's |
| Lines wrap at other places | Most decks | | Fonts the browser lacks (00003 D4). Where a line wraps also changes where anchored text sits |

The slides were counted by searching each slide part's XML: for `a:normAutofit` with no `fontScale`, and for a break followed by a paragraph end that states a size. The other differences 00003 and 00004 list still hold.
