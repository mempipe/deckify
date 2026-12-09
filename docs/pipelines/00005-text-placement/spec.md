# Text placement: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-09, approval: the operator approved the intent.
- 2026-12-09, decisions: the operator approved D1 to D7.
- 2026-12-09, decisions: the operator approved D8.
- 2026-12-09, done: the operator confirmed the outcome.

## Reading

### D1 — A body's placement is read when the deck opens, attribute by attribute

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

The text is inset from each edge of its shape by D1's inset for that edge. The anchor places the text inside the inset box.

| Rule | What the deck stated | What the PDF showed |
| --- | --- | --- |
| No insets | All four 0, `anchor="ctr"` | Text against the box's left edge, centred top to bottom |
| Stated insets | `lIns` half an inch, `tIns` a quarter inch, right and bottom 0 | Text half an inch from the left and a quarter inch from the top |
| The default | No insets stated | Text 0.1 inch from the left and 0.05 inch from the top |

### D4 — Text that does not wrap overflows on the side its alignment leaves open

With `wrap="none"`, each line is as long as its text. A line longer than its shape overflows:

- both ways, evenly, for centred text;
- to the left for right-aligned text;
- to the right otherwise. Left-aligned and justified lines were not in the probe.

| Rule | What the deck stated | What the PDF showed |
| --- | --- | --- |
| Centred | `wrap="none"`, a centred line longer than its box | One line out of both sides of the box by the same amount |
| Right-aligned | The same, right-aligned | One line ending at the box's right edge and out of its left |

### D5 — Text that shrinks is drawn at the scale and spacing it states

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

### D8 — No space is drawn above a body's first paragraph or below its last, unless the body asks

Overturns: 00003 D3, for the space before a body's first paragraph and after its last.

A paragraph's space before, `a:spcBef`, is drawn above every paragraph of a body except its first. Its space after, `a:spcAft`, is drawn below every paragraph except its last. 00003 D3 drew both for every paragraph.

- **A body that states `spcFirstLastPara="1"` keeps both.** It is read with D1's other attributes, from the nearest body that states it.
- **It holds for every anchor.** With a middle or bottom anchor, the text is placed as if the dropped spacing were not there.
- **An empty first paragraph is a first paragraph.** Its space before is dropped, and the next paragraph's is kept.

**The evidence, from 2026-12-09.** Two probe decks were made from `fixtures/generated/basic.pptx` and rendered to PDF by `scripts/render_compare.py`. The engine's drawings were rasterised in headless Chrome at one pixel a point. Each table gives rows of dark pixels, in points from the top of the page.

The first probe is D5's. Each of its five bottom boxes states 12 pt before each paragraph. The first row of each box's first line:

| Box | PDF | Drawn with the space | Drawn without it |
| --- | --- | --- | --- |
| Scale and reduce | 280 | 291 | 279 |
| Scale | 282 | 293 | 281 |
| Reduce | 280 | 294 | 282 |
| Control | 285 | 296 | 284 |
| Points | 290 | 300 | 288 |

The probe's top boxes state no space before, and their first lines are drawn about 2 pt above the PDF's, as are these without the space.

The second probe held two 18 pt paragraphs in each box, with 24 pt before each or 24 pt after each. The rows its text spans:

| What the box stated | PDF | Drawn with both spaces | Drawn now |
| --- | --- | --- | --- |
| Top anchor, space before | 32 to 88 | 30 to 88 (first space already dropped) | 30 to 88 |
| Top anchor, space before, `spcFirstLastPara="1"` | 56 to 112 | 30 to 88 | 54 to 112 |
| Middle anchor, space before | 53 to 110 | 52 to 110 | 52 to 110 |
| Bottom anchor, space before | 75 to 131 | 74 to 132 | 74 to 132 |
| Top anchor, an empty first paragraph, space before | 78 to 88 | 76 to 88 | 76 to 88 |
| Bottom anchor, space after | 225 to 281 | 200 to 257 | 224 to 281 |
| Bottom anchor, space after, `spcFirstLastPara="1"` | 201 to 257 | 200 to 257 | 200 to 257 |
| Middle anchor, space after | 203 to 259 | 190 to 247 | 202 to 259 |

"Drawn with both spaces" is the engine before this decision, apart from the first row, which was drawn after the space before was first dropped. A box with neither space and a bottom anchor spans 249 to 281 in the PDF and 248 to 281 drawn.

On `zenodo-19727840-ink.pptx` slide 3, text boxes whose list style states 10 pt before were drawn about 11 pt below the PDF's. They now sit within 3 pt of it. On `zenodo-15563088-lesson-with-math.pptx` slide 3, a body opens with two empty paragraphs and the master states 10 pt before. Its first text line starts at 231 in the PDF, 240 drawn before this decision, and 230 now. 18 of the 24 fixture decks state a space before for their master's first body level, so most body text moves.

The probe decks are made by scripts in the session's scratch space, not kept in the repository. The tables state what they held.

## What waits

### D6 — Placement the intent leaves out

Each item is outside the intent's scope, or is not seen in the fixtures:

- **Vertical and rotated text,** `vert` and `rot` on the body, and text in columns, `numCol` (set by the operator in the intent).
- **`anchorCtr`,** which centres the text's column across the shape.
- **`a:spAutoFit`,** which grows the shape to fit its text. The shape is drawn at its stated size.
- **Table cell text** (set by the operator in the intent).

### D7 — The drawing does not shrink text to fit by itself

A body that states `a:normAutofit` with no scale is drawn at full size. The file format defines `a:normAutofit` as text shrunk to fit its shape. 43 slides in 6 fixture decks state it without a scale. None was seen drawn smaller in its PDF. On `zenodo-19727840-ink.pptx` slide 2, the text is at its full 28 pt in the PDF and fits its shape. Whether a PDF fits overflowing text again when it is rendered is not known. In the probe, a body whose stated scale let its text fit kept that scale.

Fitting text needs the text's height, so it needs the text measured in its fonts. The drawing leaves layout to the browser and measures nothing. The text overflows instead, as it did before this build. The intent asks for text drawn at the size and spacing it states, and this decision keeps to that.

## What still differs in text placement

From every fixture looked at on 2026-12-09 after this build: 24 decks with slides, each rendered to a PDF with as many pages as the engine drew. Titles now sit at the top, middle or bottom of their shapes as in the PDFs, inset as there. That includes the titles of `python-pptx.pptx`, `zenodo-5118798-google-slides.pptx` and `zenodo-4443968-many-layouts.pptx`. Body text sat lower than in the PDFs by its first paragraph's space before, and bottom-anchored text higher by its last paragraph's space after, until D8. Middle-anchored text sat higher by half of that space. D8 was checked on two probes and on two fixture slides, not on every fixture again. Two rows of the 00003 list are no longer true: text sitting at the top of its shape, and text that states a scale overflowing. What still differs, most visible first:

| Difference | Slides | Decks | Cause |
| --- | --- | --- | --- |
| Lines wrap at other places | Most decks | | Fonts the browser lacks (00003 D4). Where a line wraps also changes where anchored text sits |
| An empty last line is drawn at the paragraph's size, not the size its end states | 1 | 1 | `zenodo-19727840-ink.pptx` slide 1: a title ends with two breaks and a 29 pt end, and the line is drawn at the title's 60 pt. The bottom-anchored title sits higher than in the PDF. How a break's line is sized is 00003's |
| Percentage line spacing other than 100% moves the first line by half as much as in the PDF | 12 decks: 10 on a master or layout, and 9 slides in 3 decks on themselves | 12 | The PDF puts the whole change above the line's baseline. CSS splits it above and below. In the probe, a 20% reduction on 24 pt text moved the first line up 5 pt in the PDF and 2 pt in the drawing |

The slides were counted by searching each part's XML: for a break followed by a paragraph end that states a size, and for `a:lnSpc` with a percentage other than 100%. 43 slides in 6 decks state `a:normAutofit` without a scale, and none was seen to differ (D7). The other differences 00003 and 00004 list still hold.
