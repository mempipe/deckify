# Alternate content: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-20, number: the operator chose 00014 for this pipeline. The earlier 00014 draft, in closed PR #28, never reached `main`.
- 2026-12-20, what the inspection reports: the intent asked, "Should the inspection report what the selected content holds, such as a picture? It would let an agent tell an equation or an ink stroke from other markup. Or should it keep reporting only the element name, as it does now?" The operator ruled that the inspection keeps reporting only the element name for now.
- 2026-12-20, approval: the operator approved the intent.
- 2026-12-21, the embedded object: the operator accepted that the fixture's object is named by its content type, because its picture is EMF. Drawing EMF is deferred, and tracked in [issue 29](https://github.com/mempipe/deckify/issues/29). It comes back when a pipeline takes up that item.
- 2026-12-26, the standard comes first: the operator ruled that a decision that breaks the standard gives way to it, with PowerPoint followed for compatibility. They asked for the embedded object of 00008 to be fixed here. D5 is the fix.
- 2026-12-26, exceptions: the operator ruled that the engine may differ from the standard only where PowerPoint does, for interoperability. They asked for the existing decisions to be checked against Part 1. D6 lists what stays as an exception, and D7 what changed.
- 2026-12-26, decisions: the operator approved D4 to D7, and deferred shape locks to [issue 32](https://github.com/mempipe/deckify/issues/32).
- 2026-12-26, two more places: the operator asked for a layout's placeholder and a paragraph's text inside alternate content to be fixed here. D2 records both.
- 2026-12-26, one place for the rules: the operator chose to have every reader follow Part 3, and to lock what stands inside alternate content, over blocking only the edit that saved two text bodies. D8 records it. They also approved two more exceptions in D6, for gradients, and the locks added to D5.
- 2026-12-26, closing: the operator approved D9, and confirmed the pipeline done. Three editor gaps found by the review are tracked apart: [issue 35](https://github.com/mempipe/deckify/issues/35), [issue 36](https://github.com/mempipe/deckify/issues/36) and [issue 37](https://github.com/mempipe/deckify/issues/37).

## Selection

### D1 — The engine selects a branch by the rule of Part 3

The rule is [ECMA-376](https://ecma-international.org/publications-and-standards/standards/ecma-376/) Part 3, Markup Compatibility and Extensibility, 5th edition, December 2015, §9.3. For an `mc:AlternateContent`, the engine selects:

1. **the first `mc:Choice` whose `Requires` names only namespaces the engine understands;**
2. **otherwise the `mc:Fallback`;**
3. **otherwise nothing.**

§9.4, item 3b, replaces the `mc:AlternateContent` with the content of the selected branch, and removes it when no branch is selected.

`Requires` lists namespace prefixes, separated by white space. Each prefix is resolved where the `mc:Choice` is, so a declaration on the Choice itself counts.

**The namespaces the engine understands** are the ones its shape reader models. Part 3 calls this set the application configuration (§3.1), and the namespaces in it understood namespaces (§3.7):

- PresentationML, `http://schemas.openxmlformats.org/presentationml/2006/main`;
- DrawingML, `http://schemas.openxmlformats.org/drawingml/2006/main`;
- relationships, `http://schemas.openxmlformats.org/officeDocument/2006/relationships`.

Every Office extension is outside that set, such as `p14`, `a14` and VML. So every `mc:AlternateContent` in the fixtures selects its fallback.

**A Choice with no `Requires`, or with a prefix that is not declared, is not selected.** Such markup does not conform: §7.6 requires `Requires` to list one or more namespace prefixes. Skipping the Choice takes the branch every reader can use.

**Why not always take the fallback.** It gives the same drawing for every fixture, and it is a line shorter. But a Choice that needs only what the engine reads is content the rule says to show, and 00011 D8 makes the standard primary.

## Drawing

### D2 — The selected content is drawn, and nothing else sees it

Overturns: 00002 D2, which draws nothing for opaque markup.

The shapes in the selected branch are read as a slide's shapes are. The drawing draws them where the `mc:AlternateContent` stands, inside the same group, in the same space. Nothing else changes:

- **The inspection is unchanged.** The `mc:AlternateContent` is still one opaque shape with its element name, as the operator ruled. The drawing reads the selected shapes when it draws them, so the inspected deck never holds them.
- **No command reaches them.** A command finds a shape through the inspection's shapes and their children, and the selected shapes are in neither.
- **The export copies the markup as it was.** It walks a shape's children, not the selected shapes, so nothing in them is written.
- **Later shapes keep their IDs.** A shape's ID counts the shapes before it on its slide. The selected shapes are counted on their own, under the ID of their `mc:AlternateContent`, so the shapes after it are numbered as before.
- **A selected placeholder with no frame of its own takes its layout's,** as a slide's placeholder does. Both equations in `zenodo-15563088-lesson-with-math.pptx` are such placeholders.
- **A slide's placeholder also takes from a selected one.** A layout's or master's placeholder inside alternate content gives its frame and text styles as any other does. A new slide still gets only the layout's placeholders outside alternate content, because the intent keeps commands unchanged.
- **Text inside alternate content in a paragraph is drawn in its place.** It is still one opaque character of the paragraph's text, so offsets and commands do not change, and an edit beside it copies the markup. The drawing marks it as one character for the editor, as it marks a field.
- **The selected shapes carry no dashed frame.** The dashed frame marks a shape the editor can select. These cannot be selected, as a layout's shapes cannot.

### D3 — An embedded object is drawn as the picture of its selected `p:oleObj`

Overturns: 00002 D2, which labels an embedded object `ole`.

A graphic frame that holds an embedded object is drawn as the picture of the `p:oleObj` that D1's selection gives. That is the image its `p:pic` fills with. Without such a picture, the frame is still drawn as an outline labelled `ole`.

- **The picture is drawn as a `p:pic`'s is.** An image a browser shows is embedded. Any other is named by its content type, as [00002](../00002-slide-render/spec.md) names one.
- **The fixture's object is named, not shown.** Its picture in `zenodo-5007775-ole-figures.pptx` is EMF, so it is drawn as an outline labelled `picture: image/x-emf`. The engine draws no EMF anywhere. Two of the 19 real-world decks hold EMF images, 8 in all. So the intent's outcome is not met for this object. The operator accepted that and deferred drawing EMF, as recorded above.
- **The picture fills the graphic frame,** not the frame its own `p:pic` states. The graphic frame is what a move or a resize changes. [00008 D1](../00008-embedded-object-frames/spec.md#d1--a-moved-embedded-object-leaves-no-legacy-shape-behind) writes the picture's own frame equal to it on export.
- **A `p:oleObj` outside any `mc:AlternateContent` is drawn the same way.** It is the only branch there is, and the same code reads it.

### D4 — What the selected content draws stays out of the way

The review of D2's build found two ways the selected content got in the way:

- **A click passes through the selected shapes** to the shape under them. Unlike a layout's shapes, they are drawn over the slide's. Without this, a click on an ink stroke over a slide's text does not reach the text, and the editor clears the selection instead.
- **A layout's or master's placeholder in the selected branch is not drawn,** since [00004 D3](../00004-fills-and-backgrounds/spec.md#d3--a-slides-background-and-the-shapes-behind-it) shows a layout's and master's placeholders only through the slide's. Without this, the placeholder's prompt shows on every slide using that layout.

A placeholder inside a group on a layout or master is still drawn, with or without alternate content. That gap is 00004's, and is tracked in [issue 29](https://github.com/mempipe/deckify/issues/29).

## Export

### D5 — A moved embedded object takes its legacy shape with it

Overturns: 00008 D1, for the legacy shape, which it removes.

Overturns: 00008 D2, for an object with no fallback picture, which it locks.

When an embedded object's frame, or the frame of a group holding it, changes, export writes the new place in every part of the file that states it:

- the graphic frame;
- the fallback picture's frame, as 00008 D1 has it;
- the legacy shape the object's `spid` names, in the `left`, `top`, `width` and `height` of its `style`.

Nothing is removed, so the `mc:AlternateContent` keeps its choices and fallback.

**Why.** The `mc:Choice` of such an object holds a `spid` and no picture. ECMA-376 Part 4, 5th edition, December 2016, §16.4.1.2 says the shape a `spid` names "contains all coordinate anchoring information". 00008 D1 removed that shape and kept the `spid`. A consumer that understands VML selects the Choice (Part 3, §9.3), and was left with an object with no place and no picture. PowerPoint hid this, because it draws the fallback's picture.

**The legacy shape's place is where the object shows on the slide,** in points. For an object in a group, that is its frame through each group's scale, rotation and flip. Its size is not turned. PowerPoint draws a second picture wherever the shape states another place.

**What is locked.** The frame of the object, and of every group holding it, is locked when a legacy drawing part cannot be read, as in 00008 D2, or when the legacy shape cannot be placed:

- it is inside a `v:group`, whose shapes state their place in the group's own units;
- it has no `style`;
- another embedded object names it too, and one shape cannot be where two objects are;
- another slide relates to the same legacy drawing part, as a script that copies a slide with its relationships leaves it.

A group is also locked when alternate content in it holds an embedded object with a legacy shape, in any branch. No command reaches that object, so its shape would stay behind.

An object with no fallback picture is no longer locked. Its legacy shape is its only picture, and it now stays.

**Why not write the fallback's object alone.** That conforms too, and needs no geometry. But it drops the `mc:AlternateContent`, which the intent has every export keep.

**The evidence, from 2026-12-26.** Each copy starts from `fixtures/real-world/zenodo-5007775-ole-figures.pptx`, slide 2. The engine moved the object or its group, and PowerPoint's shapes were read back through AppleScript.

| Copy | Pictures of the object PowerPoint shows |
| --- | --- |
| Moved, in no group | One |
| Moved, with no fallback picture | One |
| In a group that scales it by half, moved | One |
| The same, with the group flipped across | One |
| The same, with the group turned 30° | One |
| The same, with the group turned 90° and flipped down | One |
| By hand: a scaled group, the legacy shape at the object's place in the group's child space | Two |
| By hand: a turned or flipped group, the legacy shape at the object's place before the turn | Two |

Not tested: programs other than PowerPoint, and a group in a turned group.

## Following the standard

The engine's recorded rules were checked on 2026-12-26 against ECMA-376 Part 1 (5th edition, December 2016), Part 3 (5th edition, December 2015) and Part 4 (5th edition, December 2016). Clauses below are in Part 1 unless they say otherwise. Part 2, on packaging, was not checked. [Issue 33](https://github.com/mempipe/deckify/issues/33) tracks it.

### D6 — The engine differs from the standard only where PowerPoint does

These rules stay. In each, PowerPoint was seen to differ from the standard, and the engine follows it so a deck looks the same in both.

| What the standard says | What PowerPoint and the engine do | Evidence |
| --- | --- | --- |
| An outline that states no width has a width of 0 (§20.1.2.2.24) | Draw it 0.75 pt wide | Below |
| A line that states no cap has square ends (§20.1.2.2.24) | End it flat, at the line's end | Below |
| `a:masterClrMapping` uses the master's colour mapping (§20.1.6.6) | On a slide, use its layout's override where there is one | Below, and [00003 D2](../00003-text-formatting/spec.md#d2--the-order-text-takes-properties-in) |
| Text in a shape takes the master's other style, and text in a text box its body style (§19.3.1.35) | Both take the presentation's default style and neither of the master's | Below, and 00003 D2 |
| The same clause, for a table cell | The table's font and colour cover the other style's | [00007 D6](../00007-tables/spec.md#d6--cell-text-takes-the-masters-other-style-and-the-tables-defaults) |
| A graphic frame's stated size is the size shown (§19.3.1.53, §20.1.7.3) | A table is as wide as its columns and as tall as its rows need | [00009 D1](../00009-table-inspected-size/spec.md#d1--a-table-reads-as-wide-as-its-columns-and-as-tall-as-the-larger-of-its-frame-and-its-rows) |
| A cell's own left and top lines are its borders (§21.1.3.7, §21.1.3.9) | Inside a table, the cell before the edge decides. An edge nothing states is a thin black line | [00007 D3](../00007-tables/spec.md#d3--each-edge-between-cells-takes-one-line) |
| `useBgFill` fills a shape with the slide's background (§19.3.1.43) | A fill the shape states is over it | [00004 D6](../00004-fills-and-backgrounds/spec.md#d6--a-shape-can-be-filled-with-the-slides-background) |
| A `scaled` linear gradient runs along `(w cos x, h sin x)`, with its lines of one colour at right angles to that (§20.1.8.41) | Stretch the lines of one colour with the shape. At 45° they run along its other diagonal | Below |
| A path gradient starts at the edges of its focus rectangle (§20.1.8.31) | A circle starts at the focus's centre, whatever its size | Below |
| The shape a `spid` names places an embedded object (Part 4, §16.4.1.2) | The graphic frame places it. D5 keeps the two the same | [00008](../00008-embedded-object-frames/spec.md#where-powerpoint-and-the-standard-differ) |

**The evidence, from 2026-12-26.** Probe decks were made from `fixtures/generated/basic.pptx`, and PowerPoint saved each as a PDF, measured at 288 pixels an inch:

| What the probe stated | What the PDF showed |
| --- | --- |
| Lines with no width, and of 0, 0.25, 0.5, 0.75 and 1 pt | The one with no width as thick as the 0.75 pt line. Nothing at 0 |
| Four 20 pt lines, with no cap and with `flat`, `sq` and `rnd` | No cap ends where `flat` does. The other two reach 10 pt further |
| A layout that overrides `tx1`; a slide with `a:masterClrMapping`, and one with no mapping | The layout's colour on both |
| Master's body style 20 pt blue and other style 30 pt red. The presentation's default style absent, empty, stating only a size, and stating only a colour | A text box, a shape and a footer never blue or red, nor 20 or 30 pt |
| A 300 by 100 pt shape, red to blue at 45° with `scaled="1"` | (189, 44, 187) at five points along the shape's other diagonal. Along the standard's line, from (228, 42, 133) to (135, 47, 226) |
| Three circle gradients: no focus, a focus that is a point, and one inset 25% on each side | The same colours in all three |

The probe decks are made by a script in the session's scratch space, not kept in the repository. The table states what each one held.

What would overturn a row: PowerPoint following the standard there.

### D7 — The rules PowerPoint gives no reason to break follow the standard

Overturns: 00001 D4, for `docProps/app.xml`, which it does not update.

Overturns: 00001 D6, which lists what a command refuses.

Overturns: 00004 D4, which draws every path gradient as a circle and stretches every linear one with its shape.

| What the standard says | What the engine did | What it does now |
| --- | --- | --- |
| A path gradient follows a circle, a rectangle or the shape (§20.1.10.38), out from its focus rectangle (§20.1.8.31) | Drew every one as a circle | Follows the path named. A rectangle and the shape are drawn as 64 bands of colour, out from the focus. D6 has the circle's exception |
| A linear gradient's angle stretches with the shape only when `scaled` (§20.1.8.41) | Always stretched it | Stretches it only then, as D6 says |
| `a:scrgbClr` holds linear light, so 50% is `BCBCBC` (§20.1.2.3.30) | Read it as sRGB, `808080` | `BCBCBC` |
| `a:alphaMod` and `a:alphaOff` change the opacity (§20.1.2.3.2, §20.1.2.3.3) | Ignored both | Applies both |
| A `hidden` shape is not displayed (§19.3.1.12) | Drew it | Does not draw it |
| A length may carry its unit, and a percentage its sign (§20.1.10.16, §20.1.10.40) | Read `1in` as 0 and dropped `50%` | Reads both |
| A `pin` guide checks its lower bound first (§20.1.9.11) | Sorted the bounds | Checks in order |
| A place or size has a largest value (`ST_Coordinate`, §20.1.10.16) | Wrote any | Refuses a command beyond it |
| `Slides`, `Words`, `TitlesOfParts` and the like describe this document (§22.2.2) | Left them as they were in the source | Writes the slide count, and drops the other counts and lists when slides or text change. All are optional |
| A reader must stop at a namespace `mc:MustUnderstand` names and it does not understand (Part 3, §9.4) | Opened the deck | Refuses it, and names the namespace |
| `mc:ProcessContent` shows what an ignorable element holds (Part 3, §7.3, §9.2) | Left it out | Draws it, as D2 draws a selected branch |
| Alternate content is replaced wherever it stands (Part 3, §9.4) | Read it only around a slide's shapes and an embedded object | Reads it everywhere (D8) |

The slide list is also written with the tag the source gave it. An entry could otherwise name a prefix that only that tag declared.

D1's three namespaces are the ones `MustUnderstand` and `ProcessContent` are checked against.

**PowerPoint agrees.** In probes on 2026-12-26 it followed the standard on rectangle and shape gradients, on a linear gradient's angle that is not `scaled`, and on `a:scrgbClr`, both opacity modifiers, `hidden`, units, percent signs and `ProcessContent`. A deck whose slide says `MustUnderstand` for an unknown namespace did not open within 45 seconds, and was not looked at further. The other rows were not probed.

**What stays apart, and is not a rule:**

- A table cell's gradient is still a CSS gradient. Its angle does not stretch when `scaled`, and a path gradient there is its first colour (00007 D7).
- A colour stated as `a:hslClr` or `a:prstClr` is not read, so its fill is not drawn. PowerPoint draws both. This and the cell gradients are tracked in [issue 29](https://github.com/mempipe/deckify/issues/29).
- `a:spLocks` says an application should not move, resize or edit a shape it locks (§20.1.2.2.34). Commands still do. The clause recommends and does not require. The operator deferred it to [issue 32](https://github.com/mempipe/deckify/issues/32).

### D8 — Every reader follows Part 3, and no edit is made inside alternate content

Overturns: 00001 D6, which lists what a command refuses.

Part 3, §9.4, replaces alternate content wherever it stands. So `compat.rs` gives every reader of a part its elements, and no reader looks for alternate content itself. The same goes for an ignorable element: its content is given where the file says to process it, and nothing is given where it does not.

**Among a slide's shapes and a paragraph's runs, the markup keeps its place.** Alternate content, or an ignorable element, is still one opaque shape or one opaque character there, even when it shows nothing. The inspection reports it, and the shapes and text after it are numbered past it. Commands name shapes and text by those numbers, and D2 keeps them as they were. D2 says how what it holds is drawn.

**What stands inside such markup is shown but not edited.** An edit writes one value. It would drop the markup around it, or leave the other branches with the old value. Each refusal says why:

| What | Refused when |
| --- | --- |
| Editing a shape's text | The text body, or anything in it that an edit writes anew, is inside such markup. So is a shape's text when only a branch that is not selected holds a text body |
| Moving or resizing a shape | Its frame is inside such markup, or only a branch that is not selected holds one |
| Adding, deleting or moving a slide | The slide list, or an entry in it, is inside such markup, or the list holds anything else but entries |

Text beside alternate content in a paragraph is still edited, and the edit copies the markup.

**Why lock instead of writing every branch.** The branches need not hold the same thing, so there is no one edit to make in each. No fixture has text, a frame or a slide's entry inside alternate content. What would overturn it: a real deck that does.

### D9 — The shared state has a new format, `deckify-engine.yrs/2`

Overturns: 00001 D8, which names the format `deckify-engine.yrs/1`.

Every replica starts from a seed: all the text of the deck that can be edited, as numbered items. An edit names its place by those numbers. D8 locks some of that text and finds text the engine used to miss, so for some decks this engine writes another seed from the same file. An edit made by an older engine would then land in other text, with no error.

The format is what keeps such engines apart. Joining a saved session checks it, and a shared room's name starts with it ([00011](../00011-browser-editor/spec.md)). So a session saved by an older engine is refused, and an older editor and a newer one given the same room do not exchange edits. An update on its own names no format, so a caller with its own transport must keep the formats apart, as 00001 D8 has it keep the bases apart.

**What it costs.** Every session saved by an older engine is refused, for any deck, though the seed is the same for all 26 fixtures. The person still has the file, and loses the edits not yet exported from the session. The published editor package, 0.1.1, writes the older format.

**Why not refuse only the decks whose seed differs.** That was built and dropped. Comparing the seeds' lengths missed two seeds of the same length. It also never saw an older editor that joined a newer room, because the check is not in the older editor and an update carries no seed.
