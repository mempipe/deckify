# Edit text formatting: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-28, the request: bold, italic, underline, size and colour come first.
- 2026-12-28, approval: the operator approved the intent. Colours come from the deck's theme or are chosen freely. A session saved by version 0.2.0 may be refused.

## Decisions

### D1 — A formatting command puts the two ends of a range in the text

Proposed: awaiting operator approval.

`format_text` names a stretch of one paragraph and any of `bold`, `italic`, `underline`, `size` and `color`. It adds two items to the text body's sequence: one that starts a range and says what it sets, and one that ends it. The characters are not touched. This follows docxify 00002 D3.

- **Text typed inside the range by someone else takes its formatting,** because the text lands between the two ends.
- **Undo removes both ends,** so it takes back that command and nothing else. A value another person set at the same time then shows.
- **Deleting the last text a range holds in a paragraph deletes its ends too.** Otherwise text typed there later would take formatting nobody can see.
  - Text someone else types in the range at the same time stays, without its formatting.
  - Undoing the deletion brings the text back with its formatting. If someone else had set it, their undo no longer takes it back, as with text they typed.
- **A range whose end has not arrived sets nothing.** Updates can arrive in any order.

The ends are not part of the text. Offsets in commands and in the inspection count characters, as before.

**Why not delete the characters and add them again with new formatting.** Two people formatting one word would each add it, and it would show twice.

**Why not Yrs's own text formatting.** A text body is a sequence of characters, paragraph marks and kept markup, each with the source properties it takes (00001 D7). Moving it to Yrs's text type would replace that model, and its undo, to gain what two items give.

### D2 — The later command holds, for each property on its own

Proposed: awaiting operator approval.

Each range carries a turn, one past the highest its author could see in the text body. Of the ranges over a character, the one with the highest turn holds for each property it sets. Two made at the same time have the same turn, and the range's name decides, the same for everyone.

In the table the text reads `abcde`, and the two edits happen at the same time and then sync, unless a row gives a sequence.

| # | Alice | Bob | All replicas display |
| --- | --- | --- | --- |
| 1 | Bolds `bc` | Bolds `cde` | `bcde` bold |
| 2 | Bolds `bcd` | Makes `bcd` italic, at 30 points | `bcd` bold, italic and at 30 points |
| 3 | Sets `bcd` to 30 points | Sets `cde` to 40 points | `cd` at one of the two, the same for both. If either undoes, the other's size on all they set |
| 4 | After syncing, makes `bc` plain | Bolds `abcde` first | `ade` bold. If Bob undoes, none |
| 5 | Bolds `bcd` | Types `Q` after `c` | `bcQd` bold |
| 6 | Bolds `bc` | Types `Q` after `c` | `Q` bold or plain, the same for both |
| 7 | Bolds `bcde` | Deletes `abc` | `de` bold. If Bob undoes, `bcde` |
| 8 | Bolds `bcde` | Splits the paragraph after `c` | `bc` and `de` bold, in two paragraphs |

- Every row runs in `crates/deckify-engine-yrs/tests/format.rs`, with the replicas and deliveries of the table in 00001 D7.
- `tests/pairs.rs` now runs every ordered pair of 31 single edits, four of them formatting: 8,649 runs.

Row 3 differs from a shape's offset in 00001 D7. There, undoing the value that holds returns to what it was before either.

### D3 — Typed text is put in the ranges of the character before it

Proposed: awaiting operator approval.

Overturns: 00001 D6, for text typed in an empty paragraph when the file sets no look for the paragraph's end.

00001 D6 says typed text takes the formatting of the character before it, or of the first character at the start of a paragraph. The engine now also puts it next to that character, inside every range that holds it.

**An empty paragraph has no such character, so it holds its look in a range of its own.** The range has nothing between its ends, and text typed there goes between them. The look does not depend on what happens to the lines beside it, or on someone undoing the formatting around it. Of two looks two people set there at the same time, one holds whole. A command writes the range when it leaves a paragraph empty that should not look plain:

| Command | How text typed in the empty paragraph looks |
| --- | --- |
| `format_text` on it | As it says |
| `delete_text` that empties it | As a line made above it would. Making one word in the middle of a line bold does not make the retyped line bold |
| `split_paragraph` at the end or the start of a line | As the text beside it does |

Enter inside a line leaves each half with its own ranges. Joining an empty line to one with text takes its range away.

**The look is the whole look of one piece of text: what the file set and what commands set.** The range names the source text whose properties the line takes, so its font and language go on too.

- **Properties the file states for the line's end come first,** as 00001 D6 says, with what commands set on the last text that is not a link over them. An export writes that on the line's end too (D4). They come first even when they set only a language, or nothing.
- **A link does not go on to an empty line,** so that Enter does not make more text a link. The line looks as the nearest text that is not a link, and is plain when all of it is one. A link the file sets on the line's end itself does go on. No sample deck has one.

So pressing Enter in a line gives the same result just before a deck is saved and just after it is opened again. A save can still change the result. The cases found have two causes, and both are tolerated:

- **After the save, an edit gives the line a different last text,** by deleting, splitting or joining. The end the file states keeps the look that was saved on it, and the next line has that look. Without the save, the next line looks as the new last text. PowerPoint keeps the look on the end too, when the text is deleted. Making the two agree would need the line's end to hold formatting of its own in the shared state.
- **An empty line lies inside a formatted range, and is plain by the rules above.** It then holds nothing of its own, so the range around it shows, until a save or until someone undoes that range. Pressing Enter twice inside a bold word does this, when the file states the line's end and the line's last text is plain.

PowerPoint 16.118, driven by AppleScript, gave the same results for a line added at the end or the start of a line, and for a cleared line, with two exceptions. It carries a link on, and a cleared line with no end properties took the last text's look, not the first's. The Return key itself was not tried.

In the real sample decks, 387 lines on slides end in a run that states bold, italic, underline, a size or a solid fill. The file states no end properties for 128 of them.

### D4 — An export changes only the properties a command set

Proposed: awaiting operator approval.

A formatted run gets its own copy of its source properties, with the values that were set written over them.

| Set | Written |
| --- | --- |
| Bold, italic | `b`, `i`, as `1` or `0`. A stated `0` turns off what the layout or master gives |
| Underline | `u`, as `sng` or `none`. A double or wavy underline becomes a single one |
| Size | `sz`, in hundredths of a point |
| Colour | One `a:solidFill` in place of whatever stated the text's fill. A theme colour is an `a:schemeClr`, so it follows the theme |

- **A line break and a field in the range are formatted too.** A break's size sets how tall its line is in PowerPoint. The drawing does not show that, except in an empty line. A field shows text. Markup the engine does not model is left as it is.
- **A paragraph's end properties take what commands set on the last of its text that is not a link,** when the file states them. They say how the next line looks (D3). PowerPoint does the same, and counts a link too. A paragraph with text gets none that the file did not state. An empty one gets them, because they are all it shows.
- **A paragraph no command reached is still copied as it was.**
- **Text whose fill is stated inside alternate content cannot be edited,** under 00014 D8. Writing a colour would drop the markup around the old one, and anything else in it. No sample deck has such text.

### D5 — The inspection says how text looks

Proposed: awaiting operator approval.

Overturns: 00003 D1, for the inspection, which it leaves as it was.

An agent cannot change formatting it cannot see, and the toolbar has to show it. Everything in a paragraph on a slide now has `formatting`, and so does an empty paragraph. For a line break or unknown markup, it is how text typed after it would look. For unknown markup, it leaves out what commands set there. It is the result of the text's own properties, its layout, its master, the theme and the commands, as the drawing shows it.

- **`color` is the colour drawn,** as six digits. `theme_color` names the theme's colour when the text takes one unchanged.
- **`size` is before any shrinking to fit** the text's shape.
- **A link reads as it is drawn,** underlined and in the theme's link colour, and says that it is a link. An underline or colour set on it is saved, and does not show. So the editor's two controls are off on a link, and say why.
- **Each master lists `theme_colors`,** the colours to choose from. A layout or slide that renames them lists its own, and the nearest list holds, as in the drawing. Two sample decks have slides on such layouts.

**What it costs.** The slides' part of the inspection grows from 8,294 to 9,638 bytes for `python-pptx.pptx`, and from 25,793 to 26,469 for `opc-PB001-Input1.pptx`. Layouts and masters, which are most of an inspection (#2), do not report their text's look.

### D6 — The shared state has a new format, `deckify-engine.yrs/3`

Proposed: awaiting operator approval.

Overturns: 00014 D9, which names the format `deckify-engine.yrs/2`.

An older engine reports a range's ends as damage and stops reading the deck. A new format keeps such engines apart, as 00014 D9 describes. A session saved by version 0.2.0 is refused. The operator accepted this with the intent.

### D7 — Formatting set at a caret waits in the editor for the next typed text

Proposed: awaiting operator approval.

With only a caret there is no text to format. The editor holds what was set and shows it in the toolbar. The next typed or pasted text is added and formatted in one step, so one undo takes back both. Moving the caret forgets it.

- **Nobody else sees it before something is typed.** Formatting nothing would put a fact in the shared state that no one can see or remove.
- **An empty paragraph is the exception.** It holds its own formatting (D3), so setting it there is an edit, as in PowerPoint.
- **Pressing Enter first also forgets it.** The new paragraph goes on as D3 says.
- **Someone else's edit does not move the selection off its text.** The replica holds the characters at its ends, by the names Yrs gives them, while an update is applied. So a colour chosen while a collaborator types goes where it was meant to. A caret keeps its place the same way. When someone deletes the selected text while its colour is being chosen, the choice closes. Comparing the text before and after was tried and dropped: it cannot tell which `go` in `go go go` is new.

### D8 — A mixed selection turns on

Proposed: awaiting operator approval.

Where part of the selected text is bold, the bold control is neither on nor off, and the size field is empty. Pressing bold then makes all of the text bold, and pressing it again makes all of it plain. Italic and underline work alike. An empty line between lines of text is formatted with them, and does not count as a difference.
