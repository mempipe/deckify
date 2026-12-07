# Text formatting: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-07, scope: runs and paragraphs. That means text size, font, bold, italic, underline and colour. It also means alignment, bullets, numbering, indents and spacing, and what text takes from its layout, its master and the theme. A text body's anchoring, insets and autofit wait.
- 2026-12-07, branch: the build goes on the branch of 00002 and into its pull request.
- 2026-12-07, approval: the operator chose this as the next step, which approved the intent.

## Reading the formatting

### D1 — Formatting is read when the deck opens, and only the drawing uses it

Proposed: awaiting operator approval.

The importer reads every formatting source once, beside what it already reads:

- each run's `a:rPr`;
- each paragraph's `a:pPr` and `a:endParaRPr`;
- each text body's `a:lstStyle`;
- each shape's theme font reference, `p:style/a:fontRef`;
- each master's `p:txStyles` and `p:clrMap`;
- each slide's and layout's colour map override;
- the presentation's `p:defaultTextStyle`;
- each theme's major and minor Latin fonts and its colour scheme.

They are kept in crate-private types in `style.rs`. `render` resolves them for each run and paragraph it draws.

- **The inspection does not change.** Formatting is not reported, and no command or shared fact is added. The intent keeps editing as it is, and D7 of 00001 binds any pipeline that adds a fact.
- **Each inline keeps the basis it was read from,** as a crate-private field beside the paragraph's span. A typed character names its basis (00001 D7), so typed text draws with the properties of the run it extends. Text typed into an empty paragraph takes that paragraph's end properties. Text in a new slide's placeholder takes only what the layout, the master and the theme give it.
- **A property stated nowhere stays unset,** and the drawing uses a default for it (D3).

## Where text takes what it does not state

### D2 — The order text takes properties in

Proposed: awaiting operator approval.

For a paragraph at list level L, nearest first:

1. The paragraph's own `a:pPr`. Its `a:defRPr` applies to its runs.
2. The text body's own list style at level L.
3. The layout placeholder's list style at L, then the master placeholder's. They are found as the frame is found (00001).
4. The shape's theme font reference. It gives runs a typeface and a colour, and nothing else.
5. The master's title style, for a title or centre title. The master's body style, for every other placeholder except those in the next item.
6. The presentation's default style, for text outside a placeholder, and for a date, footer or slide number placeholder.

A run takes its own `a:rPr` over the result. A level's style takes what it leaves unset from its list's `a:defPPr`.

Theme fonts (`+mj-lt`, `+mn-lt`) and scheme colours resolve through the theme of the slide's master. A scheme name such as `tx1` is looked up in the slide's colour map override, else its layout's, else the master's colour map. A colour's modifiers apply in order:

- `lumMod` and `lumOff` change the lightness in HSL.
- `tint` and `shade` mix with white or black in linear light.
- `alpha` sets the opacity.

**The evidence, from 2026-12-07.** Probe decks were made from `fixtures/generated/basic.pptx` and rendered to PDF by `scripts/render_compare.py`:

| Rule | What the probe stated | What the PDF showed |
| --- | --- | --- |
| Title and body placeholders take the master's title and body styles | Title 60 pt orange, body 24 pt blue | As stated |
| A text box and a shape in a group take the presentation's default, not the master's other style | Default 40 pt green, other style 10 pt red | 40 pt green |
| A theme font reference is over the presentation's default | Reference colour magenta, minor font | Magenta, in the theme's minor font |
| A shape's own list style is over its theme font reference | List style blue, reference magenta | Blue |
| A paragraph's own `a:defRPr` applies to its runs | 40 pt in `a:pPr` | 40 pt |
| A footer placeholder takes the presentation's default | Default 14 pt green, other style 10 pt red, body 20 pt blue | 14 pt green |
| A hyperlink is drawn in the theme's link colour, underlined | Run colour red | Link colour, underlined |
| Nothing states a typeface | No `a:latin` anywhere | Arial |

The probe decks are made by a script in the session's scratch space, not kept in the repository. The table states what each one held. Two more rules were seen in fixtures in the same run:

| Rule | Fixture | What the PDF showed |
| --- | --- | --- |
| A layout's colour map override applies to its slides | `zenodo-21982463-smartart.pptx`, slide 1: the subtitle states `bg1`, and its layout maps `bg1` to `dk1` | Dark text. With the master's map it would be white |
| `tint` mixes in linear light | `python-pptx.pptx`, slide 1: the subtitle is `tx1`, black, with `tint` 75% | #898989. Mixing the sRGB values gives #404040 |

- **No text was seen to take the master's other style.** It is not read.
- **`shade` is taken to mix in linear light like `tint`.** No fixture or probe measured it.

## Drawing

### D3 — How formatting becomes HTML

Proposed: awaiting operator approval.

Each paragraph is a `p` and each run or field a `span`, with inline CSS. A point is a CSS pixel, as in 00002 D1.

| Formatting | Drawn as |
| --- | --- |
| Size | `font-size`; 18 px where nothing states one |
| Typeface | `font-family`, then `sans-serif`; Arial where nothing states one |
| Bold, italic | `font-weight`, `font-style` |
| Underline, strikethrough | `text-decoration`; any kind of either is drawn as a single line |
| All capitals, small capitals | `text-transform: uppercase`, `font-variant: small-caps` |
| Superscript, subscript | Two thirds of the size, moved by the baseline's fraction of the full size |
| Colour | `color`, with `rgba` when it has an alpha (D2) |
| Hyperlink | The theme's `hlink` colour, underlined |
| Alignment | `text-align`; distributed is drawn as justified |
| Left margin, first-line indent | `padding-left`, `text-indent` |
| Space before and after | `padding-top`, `padding-bottom`. A fraction of a line is that many times 1.2 times the paragraph's first size |
| Line spacing | A fraction of a line is a `line-height` of 1.2 times it; points are a `line-height` in pixels |
| Bullet character, number | A `span` in the hanging indent, in the first run's properties without underline, strikethrough or baseline. The bullet's own font, colour and size replace the run's |
| Empty paragraph | A line of its end properties' size |

- **Padding, not margin, holds the paragraph spacing.** CSS collapses adjacent margins, and the space after one paragraph adds to the space before the next.
- **A single line is taken as 1.2 times the text size, and a bullet adds no height to its line.** The bullet's `span` has a `line-height` of 0. With the browser's own line height, each bulleted line drew about 1 px lower than the one before. In a probe list of nine numbered 18 pt paragraphs, the rendered PDF's lines were 21.6 px apart and the drawing's 22.6 px. With a `line-height` of 0, the drawing's lines are 21.6 px apart. A 75% Wingdings bullet stays at the PDF's height, where a top-aligned bullet rose 4 px.
- **Superscript size was measured.** In the rendered PDF at 576 pixels per inch, a raised digit was 92 pixels tall beside a 138-pixel capital of the same run size.
- **Numbering counts each level's consecutive paragraphs with one scheme and one start number.** A paragraph with no `startAt` starts at 1. A changed start number starts a new count, as does a character bullet. A deeper paragraph or an empty one does not restart it. A paragraph at a shallower level resets the deeper levels. A rendered PDF of a probe list showed each of these on 2026-12-07, apart from the empty paragraph, which the earlier probe showed. The arabic, Latin letter and Roman schemes are drawn with their period, right parenthesis, both parentheses or plain forms. Any other scheme is drawn as an arabic number with a period.
- **No bullet is drawn on an empty paragraph.**

### D4 — What still waits

Proposed: awaiting operator approval.

Each item is low in the fixtures or outside the intent's scope:

- **East Asian and complex-script fonts** (`a:ea`, `a:cs`). Only the Latin font is read.
- **A font the browser does not have** falls back to its default sans-serif. The rendered PDF used another substitute, so widths differ. The theme of `basic.pptx` names Carlito, which neither machine had. A font without a bold face is drawn bold by the browser and not in the PDF: Calibri Light in `zenodo-15563088-lesson-with-math.pptx`.
- **Bullet size in points** (`a:buSzPts`) and **picture bullets** (`a:buBlip`) are not read.
- **Character spacing, kerning, highlight, gradient or picture text fill, text outline and text effects.**
- **Tab stops.** A bullet wider than the hanging indent pushes the text over, where the format moves it to the next tab stop.
- **Right-to-left paragraphs.**
- **Table cell text** stays at 18 px, as the intent leaves tables out.

## What still differs in text

From every fixture looked at on 2026-12-07 after this build: 24 decks with slides, each rendered to a PDF with as many pages as the engine drew. Size, colour, bold, italic, alignment, bullets and numbering agreed with the PDFs in the decks looked at, apart from the light text in the table below: `python-pptx.pptx`, `zenodo-5118798-google-slides.pptx`, `zenodo-21982463-smartart.pptx`, `zenodo-15563088-lesson-with-math.pptx`, `zenodo-4443968-many-layouts.pptx`, `zenodo-11399967-cropped-pictures.pptx`, `zenodo-4989106-merged-tables.pptx` and `opc-PB001-Input1.pptx`. What still differs, most visible first:

| Difference | Where it was seen | Cause |
| --- | --- | --- |
| Text sits at the top of its shape where the file centres it or puts it at the bottom | Titles in most decks | Anchoring and insets, outside this intent |
| Light text is invisible | 7 slides in 5 decks: `zenodo-15563088-lesson-with-math.pptx` slide 2, `zenodo-19727840-ink.pptx` slides 3, 4 and 6, `zenodo-21982463-smartart.pptx` slide 5, `zenodo-23193177-svg-guide.pptx` slide 1, `zenodo-904801-vertical-text.pptx` slide 1 | It is white on a shape fill or panel the drawing does not draw. Before this build the drawing showed it in black |
| Table text is 18 px in one font | Every deck with a table | Table cell text, outside this intent |
| Lines wrap at other places | Most decks | Fonts the browser lacks (D4) |
| Text that the file asks to shrink overflows | 7 slides in 4 decks state a `fontScale` | Autofit, outside this intent |
| Letters are not spaced out | 4 slides in 2 decks state character spacing | D4 |

The slide and deck counts were made by searching each slide part's XML, as in 00002. The light text was found by searching the drawn SVGs for text whose colour has every channel at E0 or above. East Asian and complex-script fonts are stated on 48 slides in 11 decks, but the fixtures hold only Latin and Greek text, so leaving them out changes nothing drawn there.
