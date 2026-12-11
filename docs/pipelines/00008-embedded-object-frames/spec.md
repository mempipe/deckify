# Embedded object frames: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-11, approval: the operator approved the intent.
- 2026-12-11, refuse or rewrite: the intent asked, "Should `move_shape` and `resize_shape` refuse an embedded object, or rewrite all three places the file states it? Refusing is the small change: the inspection marks the frame `move_locked` and `resize_locked`, as a table is marked `resize_locked`. Rewriting needs a probe to learn which place PowerPoint draws the extra picture from. It then rewrites the fallback picture's frame, and the legacy drawing shape's position, which VML states in points in a CSS `style` attribute." The operator leaned to rewriting, and asked for a PowerPoint probe first, and for the engine to follow what PowerPoint does. D1 records the result.
- 2026-12-11, decisions: the operator approved D1.
- 2026-12-11, review: the operator approved D2, and ruled that the export keeps each `spid`. D1 changed to match.
- 2026-12-11, done: the operator confirmed the outcome.

## Frames

### D1 — A moved embedded object leaves no legacy shape behind

Overturns: 00001 D4, for an embedded object whose frame or group frame changed. D4 rewrites only the changed frame values.

An embedded object is a graphic frame holding `p:oleObj`. When its frame, or the frame of a group holding it, reads differently from the source, export changes two things:

- **The fallback picture's frame is written as the object's frame.** That is `a:xfrm` in the `p:pic` inside each `p:oleObj`. PowerPoint places the object by its frame and ignores this one, but writes it so when it saves a moved object. Its effect on other programs is not tested.
- **The legacy shape the object's `spid` names is removed from its part.** PowerPoint draws it as a second picture, at the place it states, whenever it differs from the frame. The rest of the part is copied.

The object is still drawn. PowerPoint takes its picture from the fallback, as it does in a deck it saved itself.

**The `spid` stays.** Part 4 of the standard requires it on a `p:oleObj` with no `p:pic` of its own, which is what the `mc:Choice` holds. PowerPoint draws the object once with or without it. Keeping it is also less to write. It then names a shape that is gone. PowerPoint does the same when it saves an object that had no fallback picture.

**Why remove the legacy shape, not rewrite its position.** Both stop the second picture. PowerPoint's own save goes further: whenever it saves this deck, edited or not, it writes no legacy drawing part and no `spid`. Removing the shape follows that, and needs no reading of VML's units or group coordinates. Removing the whole part instead would mean removing the slide's relationship to it, and keeping the shapes of controls that share it. The splice touches only the moved object.

Where the legacy shape cannot be removed, D2 locks the frame instead.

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

PowerPoint moved and resized the object itself through AppleScript and saved the deck. The saved slide has no `spid`, and no relationship to a legacy drawing part, and the package has no such part. Its fallback picture's frame equals the object's frame. PowerPoint saves the unedited deck the same way, without the legacy drawing.

PowerPoint's PDF of the moved copies was looked at too. With the legacy shape removed or rewritten, slide 2 draws the object once, as in PowerPoint's own moved deck. As the engine moved it, the slide draws it twice, offset.

Not tested:

- a legacy shape inside a `v:group`;
- programs other than PowerPoint.

### D2 — An embedded object whose legacy shape cannot be removed cannot be moved

Overturns: 00001 D6, which lists what `move_shape` and `resize_shape` refuse.

D1 needs to remove the object's legacy shape. Where it cannot, the object's frame is locked, and so is the frame of every group holding it. The inspection gives the reason, and `move_shape` and `resize_shape` refuse it. That happens in two cases:

- **A legacy drawing part the slide relates to cannot be read as XML.** It is not well-formed, not UTF-8 or UTF-16, or missing. PowerPoint still draws the shapes in a part that is not well-formed or not UTF-8, so moving the object would leave the second picture. PowerPoint cannot show a slide whose part is missing even unedited, so the engine cannot tell what removing a shape would do there.
- **The object names a legacy shape and has no fallback picture.** That legacy shape is its only picture. A picture counts only outside every `mc:Choice`, in the `mc:Fallback` or in an object with no alternatives. A consumer that does not understand a Choice takes the Fallback (Part 3, §9.3), so a picture in a Choice may not be there for it. Without the legacy shape, PowerPoint cannot show the slide, or asks to repair the deck.

The group is locked because moving it moves the object too, and the probe of D1 shows the same second picture.

The inspection's reason says how to clear each lock: open the deck in PowerPoint and save it. PowerPoint then writes no legacy drawing part, and gives an object without a fallback picture one. That fails for a missing part: PowerPoint wrote an empty file. The reason does not say so, because such a deck is already broken in PowerPoint before any edit.

**Why not follow PowerPoint for an object with no fallback picture.** When PowerPoint moves such an object and saves, it writes the object in the newer form: an `mc:AlternateContent` with a fallback `p:pic`, a new relationship from the slide to the picture's image, and no legacy drawing part. Doing the same means writing a picture element and a relationship. No fixture holds such an object, so the lock is the smaller change. It refuses the edit instead of writing a deck PowerPoint must repair.

**The evidence, from 2026-12-11.** Each copy starts from the D1 deck. PowerPoint opened each one through AppleScript.

| Copy | What PowerPoint did |
| --- | --- |
| The legacy drawing part missing its closing root tag, and the frame moved by hand | Drew the object, and a second picture at 96, 79 |
| One Latin-1 byte in the legacy drawing part, then moved by the engine before this decision | The same two |
| The object in a group, the legacy drawing part not well-formed, and the group moved by the engine before this decision | The group moved, and a second picture at 96, 79 |
| The `mc:AlternateContent` replaced by its Choice's `p:oleObj`, which has a `spid` and no `p:pic` | Drew the object once, as the engine reads it |
| That copy, moved by the engine before this decision | Asked to repair the deck |
| That copy, with the legacy shape removed and the `spid` kept, as the export writes now, moved or not | Could not show slide 2 |
| That copy, moved by PowerPoint and saved | Wrote the newer form, described above |
| The picture-holding `p:oleObj` in a Choice that requires an unknown namespace, and the legacy-only one in the Fallback | Drew the object once. Moved by the engine before this decision, it asked to repair the deck |
| The legacy drawing part deleted, its relationship kept, unedited | Could not show slide 2. Saved by PowerPoint, it wrote an empty file |
| The copies with the part not well-formed, with a Latin-1 byte, with no fallback picture, and with the picture only in the Choice, each saved by PowerPoint unedited | The engine no longer locks them |

## Where PowerPoint and the standard differ

The standard here is Ecma-376, fifth edition, Part 4, and the Transitional `pml.xsd`, in which `spid` and `p:pic` are both optional. The engine follows PowerPoint in each case but the first.

| What the standard says | What PowerPoint does | Evidence |
| --- | --- | --- |
| `spid` "shall be present if the parent element does not contain a child pic element" (Part 4, §16.4.1.2) | Its save of this deck writes the `mc:Choice` `p:oleObj` with neither `spid` nor `p:pic`. D1's export keeps the `spid`, as the standard asks. After a move, though, the kept `spid` names a shape that is gone, so the engine meets the next row no better than PowerPoint | PowerPoint's save in D1's evidence |
| The shape `spid` names "contains all coordinate anchoring information" (Part 4, §16.4.1.2) | It places the object by the graphic frame. It draws the legacy shape as a second picture wherever the two differ | D1's evidence |
| A VML Drawing part "shall be the target of an explicit relationship" from the slide (Part 4, §8.2) | It reads the part through the slide's relationship alone. The fixture's slide names it from no markup | D1's fixture |
| A legacy shape is named from the slide's markup, by `spid` or by a legacy drawing's shape ID (Part 4, §16.4.1.2 and §17.3.2.1) | It draws a shape that nothing names | D1's row with the `spid` removed and the shape kept |
| A part that is not well-formed XML, or whose bytes do not match its encoding, is a fatal error (XML 1.0) | It draws the shapes of such a legacy drawing part | D2's evidence |
| A consumer that selects an `mc:Choice` ignores its `mc:Fallback` (Part 3) | It draws the object's picture from the fallback `p:pic`, even when the Choice holds a `p:pic` of its own. Whether it selects the Choice here is not known | A reviewer's probe on 2026-12-11 |
