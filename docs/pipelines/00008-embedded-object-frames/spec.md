# Embedded object frames: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-11, approval: the operator approved the intent.
- 2026-12-11, refuse or rewrite: the intent asked, "Should `move_shape` and `resize_shape` refuse an embedded object, or rewrite all three places the file states it? Refusing is the small change: the inspection marks the frame `move_locked` and `resize_locked`, as a table is marked `resize_locked`. Rewriting needs a probe to learn which place PowerPoint draws the extra picture from. It then rewrites the fallback picture's frame, and the legacy drawing shape's position, which VML states in points in a CSS `style` attribute." The operator leaned to rewriting, and asked for a PowerPoint probe first, and for the engine to follow what PowerPoint does. D1 records the result.
- 2026-12-11, decisions: the operator approved D1.

## Frames

### D1 — A moved embedded object leaves no legacy shape behind

Overturns: 00001 D4, for an embedded object whose frame or group frame changed. D4 rewrites only the changed frame values.

An embedded object is a graphic frame holding `p:oleObj`. When its frame, or the frame of a group holding it, reads differently from the source, export changes three things:

- **The fallback picture's frame is written as the object's frame.** That is `a:xfrm` in the `p:pic` inside each `p:oleObj`. PowerPoint does not read it, but writes it so when it saves a moved object. Other programs that take the fallback picture read it.
- **The `spid` attribute is removed from each `p:oleObj`.** It names the object's shape in the slide's legacy drawing part.
- **That legacy shape is removed from its part.** PowerPoint draws it as a second picture, at the place it states, whenever it differs from the frame. The rest of the part is copied.

The object is still drawn. PowerPoint takes its picture from the fallback, as it does in a deck it saved itself.

**Why remove the legacy shape, not rewrite its position.** Both stop the second picture. PowerPoint's own save goes further: it writes no legacy drawing part and no `spid` at all. Removing the shape follows that, and needs no reading of VML's units or group coordinates. Removing the whole part would also drop the legacy shapes of objects nobody moved.

**What the export cannot do.** A legacy drawing part that is not well-formed XML cannot be spliced. Then the object's own frame is locked, with that reason, and the inspection says so. A group holding such an object is not locked. No fixture has a legacy drawing part that is not well-formed.

**The evidence, from 2026-12-11.** `fixtures/real-world/zenodo-5007775-ole-figures.pptx`, slide 2, holds one embedded object. Its legacy shape states `left:96pt;top:79pt;width:338pt;height:199pt`. Its frame is 96.63, 79.94, 338.5 by 199.38 points. Copies of the deck were edited, opened in PowerPoint, and each shape's frame on the slide read back through AppleScript. The move was 100,000 EMU right and 50,000 down, and the resize 500,000 EMU wider and 250,000 taller.

| Copy | Pictures of the object PowerPoint shows, in points |
| --- | --- |
| Unedited | 96.63, 79.94, 338.5 × 199.38 |
| Moved by the engine as it was | 104.5, 83.88, and a second at 96, 79, 338 × 199 |
| Moved, with the fallback picture's frame rewritten | The same two |
| Moved, with the legacy shape's position rewritten | 104.5, 83.88 only |
| Moved, with both rewritten | 104.5, 83.88 only |
| Moved, with the `spid` removed and the legacy shape kept | Two, the second at 96, 79 |
| Moved, with the legacy shape removed, with or without the `spid` | 104.5, 83.88 only |
| Resized by the engine as it was | 377.87 × 219.06, and a second at 96, 79, 338 × 199 |
| Resized, with the fallback picture's frame and the legacy shape rewritten | 377.87 × 219.06 only |
| The object wrapped in a group, and the group moved by the engine | 104.5, 83.88, and a second at 96, 79 |

PowerPoint moved and resized the object itself through AppleScript and saved the deck. The saved slide has no `spid`, and no relationship to a legacy drawing part, and the package has no such part. Its fallback picture's frame equals the object's frame.

PowerPoint's PDF of the moved copies was looked at too. With the legacy shape removed or rewritten, slide 2 draws the object once, as in PowerPoint's own moved deck. As the engine moved it, the slide draws it twice, offset.

Not tested:

- a legacy shape inside a `v:group`;
- programs other than PowerPoint.
