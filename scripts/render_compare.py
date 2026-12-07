#!/usr/bin/env python3
"""Show each slide as the engine draws it beside PowerPoint's own image.

    cargo build --release -p deckify-cli
    python3 scripts/render_compare.py --out <directory> [deck.pptx ...]

Needs macOS with PowerPoint installed, permission for the terminal to control
it, and `pdftoppm` from Poppler (`brew install poppler`). With no decks it
compares every deck under fixtures/.

For each deck it writes the engine's SVG of every slide with `deckify render`,
has PowerPoint save the deck as a PDF, and turns each page of that into a PNG.
It then writes `index.html` in the output directory, which shows every slide
of every deck in two columns. PowerPoint cannot save slide images through
AppleScript, so the PDF is the way out.

A deck fails when PowerPoint does not save it within the time limit, or when
the PDF has another number of pages than the deck has slides. PowerPoint
leaves hidden slides out of a PDF.

Do not run it with unsaved work open in PowerPoint.
"""

import argparse
import html
import json
import pathlib
import shutil
import subprocess
import sys
import tempfile

from powerpoint_check import CONTAINER, DECKIFY, ROOT, restart

SAVE = """
on run argv
	set source to item 1 of argv
	set target to item 2 of argv
	tell application "Microsoft PowerPoint"
		with timeout of 60 seconds
			open (POSIX file source)
		end timeout
		delay 1
		set p to active presentation
		with timeout of 120 seconds
			save p in (POSIX file target) as save as PDF
		end timeout
		close p saving no
	end tell
end run
"""

# Pixels per inch of PowerPoint's images: one pixel a point.
RESOLUTION = 72


def engine(deck, out):
    done = subprocess.run([str(DECKIFY), "render", str(deck), "--out", str(out)], capture_output=True, text=True)
    if done.returncode != 0:
        sys.exit(f"deckify render failed on {deck}:\n{done.stderr}")
    return [slide["file"] for slide in json.loads(done.stdout)["slides"]]


def powerpoint(deck, out, work):
    """PowerPoint's image of each slide, or the reason there is none."""
    source = work / "deck.pptx"
    pdf = work / "deck.pdf"
    shutil.copyfile(deck, source)
    pdf.unlink(missing_ok=True)
    try:
        done = subprocess.run(["osascript", "-e", SAVE, str(source), str(pdf)], capture_output=True, text=True, timeout=200)
    except subprocess.TimeoutExpired:
        restart()
        return None, "PowerPoint did not answer in 200 seconds"
    if done.returncode != 0 or not pdf.exists():
        restart()
        return None, (done.stderr or "PowerPoint wrote no PDF").strip()
    out.mkdir(parents=True, exist_ok=True)
    subprocess.run(["pdftoppm", "-r", str(RESOLUTION), "-png", str(pdf), str(out / "slide")], check=True)
    # pdftoppm pads the page number to the width of the largest.
    pages = sorted(out.glob("slide-*.png"), key=lambda path: int(path.stem.rsplit("-", 1)[1]))
    return [path.name for path in pages], None


def row(name, engine_file, powerpoint_file):
    def image(path):
        if path is None:
            return '<div class="missing">none</div>'
        return f'<img src="{html.escape(path)}" loading="lazy">'

    return f"<tr><th>{html.escape(name)}</th><td>{image(engine_file)}</td><td>{image(powerpoint_file)}</td></tr>"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True, type=pathlib.Path)
    parser.add_argument("decks", nargs="*", type=pathlib.Path)
    args = parser.parse_args()
    decks = [deck.resolve() for deck in args.decks] or sorted((ROOT / "fixtures").glob("*/*.pptx"))
    if not DECKIFY.exists():
        sys.exit("build the command line first: cargo build --release -p deckify-cli")
    if shutil.which("pdftoppm") is None:
        sys.exit("pdftoppm is missing: brew install poppler")
    if not CONTAINER.is_dir():
        sys.exit(f"{CONTAINER} is missing: is PowerPoint installed and opened once?")

    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    sections = []
    compared = []
    failed = 0
    with tempfile.TemporaryDirectory(prefix="deckify-render-", dir=CONTAINER) as work:
        for deck in decks:
            name = deck.stem
            print(deck.relative_to(ROOT) if deck.is_relative_to(ROOT) else deck)
            shutil.rmtree(out / name, ignore_errors=True)
            ours = engine(deck, out / name / "engine")
            if not ours:
                # PowerPoint writes a PDF with no pages, which is no image.
                print("  no slides")
                continue
            theirs, reason = powerpoint(deck, out / name / "powerpoint", pathlib.Path(work))
            if theirs is None:
                failed += 1
                print(f"  PowerPoint: {reason}")
                theirs = []
            elif len(theirs) != len(ours):
                failed += 1
                print(f"  PowerPoint shows {len(theirs)} slides, the engine {len(ours)}")
            else:
                print(f"  {len(ours)} slides read" if len(ours) != 1 else "  1 slide read")
            rows = [
                row(
                    f"slide {i + 1}",
                    f"{name}/engine/{ours[i]}" if i < len(ours) else None,
                    f"{name}/powerpoint/{theirs[i]}" if i < len(theirs) else None,
                )
                for i in range(max(len(ours), len(theirs)))
            ]
            compared.append(name)
            note = f"<p>{html.escape(reason)}</p>" if reason else ""
            sections.append(f'<h2 id="{html.escape(name)}">{html.escape(name)}</h2>{note}<table>{"".join(rows)}</table>')

    contents = "".join(f'<li><a href="#{html.escape(name)}">{html.escape(name)}</a></li>' for name in compared)
    (out / "index.html").write_text(
        "<!doctype html><meta charset=utf-8><title>deckify render compare</title>"
        "<style>body{font-family:sans-serif;margin:16px}table{border-collapse:collapse;width:100%}"
        "th{text-align:left;vertical-align:top;padding:4px 8px;white-space:nowrap}"
        "td{width:50%;padding:4px;vertical-align:top}img{width:100%;border:1px solid #ccc}"
        ".missing{color:#999}thead th{position:sticky;top:0;background:#fff}</style>"
        "<h1>The engine, left, and PowerPoint, right</h1>"
        f"<ul>{contents}</ul>{''.join(sections)}",
        encoding="utf-8",
    )
    print(f"{len(compared)} decks compared, {failed} failed; open {out / 'index.html'}")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
