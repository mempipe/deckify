---
status: in-progress
---

# Deck fonts

## Problem

A deck names the fonts its text uses, but does not usually carry them. The engine writes those names into the drawing, and the browser lays out the text ([00002](../00002-slide-render/spec.md)). Where the browser does not have a font, it uses a fallback of another width. Lines then break at other places, and text can run past its shape.

This is common. The themes of 17 of the 19 real-world decks name Calibri, and 9 of those decks draw text in it. Calibri comes with Microsoft's software, so many computers have none that a web page can use. On a Mac with PowerPoint installed, Calibri sits inside PowerPoint, where the browser does not see it.

Openly licensed fonts with the same widths exist, such as Carlito for Calibri. The editor gives a host application no way to supply one. [Pipeline 00012](../00012-published-editor-package/intent.md) left fonts out of the published package, and issue #13 tracks them. The slide list has a further limit: it shows each slide as an image ([00011 D6](../00011-browser-editor/spec.md#d6--the-slide-list-shows-pictures-of-the-slides)), and an image cannot use the fonts of the page around it.

### What the right widths change

`fixtures/real-world/zenodo-6746-charts-and-tables.pptx` was compared with PowerPoint on 2026-12-28. The deck has 19 slides, and its text is in Calibri.

| | Drawn today | Drawn with Carlito |
| --- | --- | --- |
| Paragraphs whose lines break as in PowerPoint | 123 of 131 | 130 of 131 |
| The same, for the 6 that wrap in PowerPoint | 1 | 6 |
| Width of a line, as a multiple of PowerPoint's (median of 38) | 1.129 | 0.999 |

- **The one that still differs is the title of slide 5.** It holds tabs, and the drawing puts tab stops in other places than PowerPoint does. It needs its font and its tab stops both put right. Issue #29 lists tab stops.
- **How it was measured.** PowerPoint 16.118 reported its own lines and widths through AppleScript, using its own Calibri. The slides drawn by the engine at `9c3ad6f` were laid out in Chrome 159 on macOS 27.0.1, which had neither font. For the second column, `@fontsource/carlito` 5.3.1 was named after Calibri in the drawn SVG.
- **What it does not show.** It is one deck in one browser, and no editor was involved. Safari and Firefox were not tried.

On 2026-12-25 the operator asked that the application using deckify supply a list of fonts, matched to the fonts a deck names. Each is given by its address. An open alternative stands in for a font such as Calibri, and the system's own font is used where there is one, as on Windows.

## Proposed outcome

The outcome is true when:

- **A host gives the editor a list of fonts.** Each entry says which font name in a deck it stands for, and the address of the font file. A font's bold and italic can have files of their own.
- **The system's font comes first.** Where the browser can use the font the deck names, the text is drawn in it, and the alternative is not downloaded.
- **The alternative is used where that font is missing,** on the slide being edited and in the slide list alike.
- **Only what is needed is downloaded.** A host can give one list for every deck. A font that no drawn text needs is not fetched.
- **The list affects only the deck.** Other text on the host's page is drawn as before.
- **The deck does not change.** An exported PPTX names the fonts it named before, and holds no added font.
- **Lines break as PowerPoint breaks them.** With Carlito given for Calibri, the comparison above, made again in the editor, gives the same line breaks for every paragraph except the title of slide 5.
- **A host that gives no list sees what it sees today.** A font that cannot be loaded leaves the text readable in the fallback.
- **Every check that passed before still passes** through `moon check --all`.

## Affected users and systems

- People who view or edit a deck in a browser that lacks its fonts.
- Host applications, first Mempipe's app. They choose the fonts, serve them and meet their licenses.
- The editor package, its documentation and the demo.

## Constraints

- **The browser still lays out the text.** The engine does not measure fonts or break lines, as the operator ruled in 00002.
- **The package ships no font files,** and names no font service of its own. It fetches only the addresses the host gives.
- **An address is one a web page can load:** on the host's own site, on another site that allows it, or a file the page already holds, as a `blob:` or `data:` address. Browsers do not let a web page read a `file://` address.
- **Fitting text to its shape is out of scope.** Issue #13 keeps that question.
- **Tab stops are out of scope.** Issue #29 lists them.
- **`deckify render` and PDF export are out of scope.** Fonts for files drawn from the command line can follow.
- **Binding decisions from earlier pipelines apply.**

## Open questions

None.
