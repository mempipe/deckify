# Deck fonts: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

All are done.

1. **The `fonts` module** (D1, D2): add a host's files under names of the editor's own, and name them in a drawing after the font they stand for.
2. **The slide list in shadow roots** (D3), looking as it does today.
3. **The `fonts` property** on `DeckEditor`, for the slide being edited and the list.
4. **The demo gives Carlito for Calibri,** with its license in the notices, and the browser check covers the outcome.
5. **Repeat the PowerPoint comparison** in the editor.
6. **Document** the property and the module in the package's README.

## What is verified, and by what

`demo:browser` is `apps/demo/scripts/check-browser.mjs`, run by `moon run demo:browser` in Chrome 159 on macOS 27.0.1. The checks marked *by hand* were scripts run once on 2026-12-28 against the built demo. They are not in the repository.

| Outcome | Verified by |
| --- | --- |
| A host gives a list, with files for bold and italic | The demo gives 28 files: 7 scripts, each regular, bold, italic and bold italic |
| The system's font comes first, and nothing is fetched then | `demo:browser`, with a font named Calibri added to the page. No machine with the real Calibri was tried. By hand: a character the system's font lacks fetches a file, unless `unicodeRange` leaves it out |
| The alternative is used on the slide and in the list | `demo:browser`, on slide 3 of `zenodo-6746-charts-and-tables.pptx`. Both checks fail when the demo gives no fonts |
| Only what is needed is fetched | `demo:browser`: 2 of the 28 files, on that deck |
| The host's other text is drawn as before | `demo:browser` measures text in Calibri outside the editor |
| An exported deck does not change | By hand: a downloaded deck holds no added font or name |
| Lines break as PowerPoint breaks them | By hand, over the deck's 19 slides, in the editor: 130 of 131 paragraphs, on the slide and in the list. The other is the title of slide 5, as the intent expects. Lines are 0.996 to 1.002 times PowerPoint's width. With the fonts kept off, 123 of 131 |
| Without a list, the editor looks as it did | By hand: up to 6 slides of each of 10 fixtures, drawn in the list and as the image 00011 D6 used. Two decks were identical. In the others up to 5.1% of a slide's pixels differed clearly. The four largest were looked at, and differ in how edges are smoothed, not in lines or shapes |
| A file that cannot be used leaves text readable | By hand: a missing file, and a weight CSS does not know. The text shows, and the console says why |
| A drawing's font names are changed wherever the engine wrote them, and nowhere else | `fonts.test.ts`, on the engine's own drawing among others |
| Two copies of the package on one page do not change each other's text | `fonts.test.ts`: they never give a font the same name |
| The page's text direction does not reach the list, as it did not reach the images | `demo:browser`, in a right-to-left page |
| The list still works as a list | `demo:browser` for choosing, adding and deleting. By hand: dragging a picture moves its slide, and a picture's content takes no clicks |
| Editing is not slower | By hand: typing on the 22-slide `zenodo-15563088-lesson-with-math.pptx`, from key to paint, three runs each. Medians 8.4 to 13.1 ms, and 9.9 to 14.2 ms on `main` |
| Every check passes | `moon check --all`, 25 tasks |

Safari and Firefox were not tried.
