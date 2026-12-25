# Alternate content: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-20, number: the operator chose 00014 for this pipeline. The earlier 00014 draft, in closed PR #28, never reached `main`.
- 2026-12-20, what the inspection reports: the intent asked, "Should the inspection report what the selected content holds, such as a picture? It would let an agent tell an equation or an ink stroke from other markup. Or should it keep reporting only the element name, as it does now?" The operator ruled that the inspection keeps reporting only the element name for now.
- 2026-12-20, approval: the operator approved the intent.
- 2026-12-21, the embedded object: the operator accepted that the fixture's object is named by its content type, because its picture is EMF. Drawing EMF is deferred, and tracked in [issue 29](https://github.com/mempipe/deckify/issues/29). It comes back when a pipeline takes up that item.
- 2026-12-26, the standard comes first: the operator ruled that a decision that breaks the standard gives way to it, with PowerPoint followed for compatibility. They asked for the embedded object of 00008 to be fixed here. D5 is the fix.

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

**Embedded object locks keep their own rule.** [00008 D2](../00008-embedded-object-frames/spec.md#d2--an-embedded-object-whose-legacy-shape-cannot-be-removed-cannot-be-moved) counts a picture only outside every `mc:Choice`. That differs from D1 only for a Choice that needs nothing beyond the three namespaces above, and no fixture holds one. The intent keeps commands unchanged, so D2 is not touched.

## Drawing

### D2 — The selected content is drawn, and nothing else sees it

Overturns: 00002 D2, which draws nothing for opaque markup.

The shapes in the selected branch are read as a slide's shapes are. The drawing draws them where the `mc:AlternateContent` stands, inside the same group, in the same space. Nothing else changes:

- **The inspection is unchanged.** The `mc:AlternateContent` is still one opaque shape with its element name, as the operator ruled. The drawing reads the selected shapes when it draws them, so the inspected deck never holds them.
- **No command reaches them.** A command finds a shape through the inspection's shapes and their children, and the selected shapes are in neither.
- **The export copies the markup as it was.** It walks a shape's children, not the selected shapes, so nothing in them is written.
- **Later shapes keep their IDs.** A shape's ID counts the shapes before it on its slide. The selected shapes are counted on their own, under the ID of their `mc:AlternateContent`, so the shapes after it are numbered as before.
- **A selected placeholder with no frame of its own takes its layout's,** as a slide's placeholder does. Both equations in `zenodo-15563088-lesson-with-math.pptx` are such placeholders.
- **The selected shapes carry no dashed frame.** The dashed frame marks a shape the editor can select. These cannot be selected, as a layout's shapes cannot.

### D3 — An embedded object is drawn as the picture of its selected `p:oleObj`

Overturns: 00002 D2, which labels an embedded object `ole`.

A graphic frame that holds an embedded object is drawn as the picture of the `p:oleObj` that D1's selection gives. That is the image its `p:pic` fills with. Without such a picture, the frame is still drawn as an outline labelled `ole`.

- **The picture is drawn as a `p:pic`'s is.** An image a browser shows is embedded. Any other is named by its content type, as [00002](../00002-slide-render/spec.md) names one.
- **The fixture's object is named, not shown.** Its picture in `zenodo-5007775-ole-figures.pptx` is EMF, so it is drawn as an outline labelled `picture: image/x-emf`. The engine draws no EMF anywhere. Two of the 19 real-world decks hold EMF images, 8 in all. So the intent's outcome is not met for this object. The operator accepted that and deferred drawing EMF, as recorded above.
- **The picture fills the graphic frame,** not the frame its own `p:pic` states. The graphic frame is what a move or a resize changes. [00008 D1](../00008-embedded-object-frames/spec.md#d1--a-moved-embedded-object-leaves-no-legacy-shape-behind) writes the picture's own frame equal to it on export.
- **A `p:oleObj` outside any `mc:AlternateContent` is drawn the same way.** It is the only branch there is, and the same code reads it.

### D4 — What the selected content draws stays out of the way

Proposed: awaiting operator approval.

The review of D2's build found two ways the selected content got in the way:

- **A click passes through the selected shapes** to the shape under them. Unlike a layout's shapes, they are drawn over the slide's. Without this, a click on an ink stroke over a slide's text does not reach the text, and the editor clears the selection instead.
- **A layout's or master's placeholder in the selected branch is not drawn,** since [00004 D3](../00004-fills-and-backgrounds/spec.md#d3--a-slides-background-and-the-shapes-behind-it) shows a layout's and master's placeholders only through the slide's. Without this, the placeholder's prompt shows on every slide using that layout.

A placeholder inside a group on a layout or master is still drawn, with or without alternate content. That gap is 00004's, and is tracked in the review follow-ups of [pull request 31](https://github.com/mempipe/deckify/pull/31).

## Export

### D5 — A moved embedded object takes its legacy shape with it

Proposed: awaiting operator approval.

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
- it has no `style`.

An object with no fallback picture is no longer locked. Its legacy shape is its only picture, and it now stays. This makes the picture rule in D1's last paragraph moot.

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
