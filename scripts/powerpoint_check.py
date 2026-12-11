#!/usr/bin/env python3
"""Open edited decks in PowerPoint and compare what it reads with the engine.

    cargo build --release -p deckify-cli
    python3 scripts/powerpoint_check.py [deck.pptx ...]

Needs macOS with PowerPoint installed, and permission for the terminal to
control it. With no arguments it runs every deck under fixtures/.

For each deck it writes the original and several edited copies with the
`deckify` command line, opens each in PowerPoint through AppleScript, and
reads back the slides, and each top-level shape's frame and text. A deck
fails when PowerPoint does not open it within the time limit, which is what
a prompt to repair or an error looks like from here, or when PowerPoint reads
something other than what `deckify inspect` reads. PowerPoint is restarted
after a failure, because a prompt stays up.

Every deck PowerPoint opens is written under PowerPoint's own container
folder, and removed afterwards. PowerPoint is sandboxed and asks for access
to each file anywhere else, one prompt a file.

Do not run it with unsaved work open in PowerPoint.
"""

import json
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
DECKIFY = ROOT / "target/release/deckify"
FIELD, RECORD = chr(31), chr(30)
# Office's apps read this folder without asking.
CONTAINER = pathlib.Path.home() / "Library/Group Containers/UBF8T346G9.Office"
# A frame read back in points, as single precision, lands this close in EMU.
TOLERANCE = 2000

READ = """
on run argv
	set fs to character id 31
	set rs to character id 30
	set buf to ""
	tell application "Microsoft PowerPoint"
		set n0 to count of presentations
		with timeout of 30 seconds
			open (POSIX file (item 1 of argv))
		end timeout
		delay 1
		if (count of presentations) ≤ n0 then return "NOT OPENED"
		set p to active presentation
		set buf to "OPENED" & fs & (count of slides of p) & rs
		repeat with i from 1 to count of slides of p
			set s to slide i of p
			repeat with j from 1 to count of shapes of s
				set sh to shape j of s
				set t to ""
				set hasText to "0"
				try
					if has text frame of sh then
						set hasText to "1"
						set t to content of text range of text frame of sh
					end if
				end try
				set buf to buf & i & fs & j & fs & (left position of sh) & fs & (top of sh) & fs & (width of sh) & fs & (height of sh) & fs & hasText & fs & t & rs
			end repeat
		end repeat
		close p saving no
	end tell
	return buf
end run
"""


def deckify(*args, stdin=None):
    return subprocess.run([str(DECKIFY), *args], input=stdin, capture_output=True, text=True)


def inspect(path):
    done = deckify("inspect", str(path))
    assert done.returncode == 0, done.stderr
    return json.loads(done.stdout)


def apply(source, commands, out):
    """Whether the batch applied. A refusal writes nothing. Any other failure
    is the engine's or the machine's, and ends the check."""
    done = deckify("apply", str(source), "-", "--out", str(out), stdin=json.dumps(commands))
    if done.returncode == 0:
        return True
    try:
        error = json.loads(done.stderr)["error"]
    except (ValueError, KeyError, TypeError):
        error = {}
    # Only a refusal names the command it refused.
    if "command" not in error:
        sys.exit(f"deckify apply failed on {source}, and not by refusing a command:\n{done.stderr}")
    return False


def apply_accepted(source, commands, out, name):
    """Writes the deck with the commands the engine accepts, and says how
    many it left out. False when it accepts none, and nothing is written."""
    if apply(source, commands, out):
        return True
    # A command can depend on the ones before it, so each is tried after
    # the ones already kept.
    kept = []
    for command in commands:
        if apply(source, kept + [command], out):
            kept.append(command)
    print(f"  {name}: {len(commands) - len(kept)} of {len(commands)} commands were refused and left out")
    return bool(kept)


def shapes(deck):
    def walk(items):
        for shape in items:
            yield shape
            yield from walk(shape.get("children", []))

    for slide in deck["slides"]:
        yield from walk(slide["shapes"])


def text_edits(deck):
    commands = []
    for shape in shapes(deck):
        body = shape.get("text")
        if not body or body["support"] != "editable":
            continue
        first = f"{shape['id']}/p:0"
        length = len(body["paragraphs"][0]["text"])
        if len(body["paragraphs"]) > 1:
            commands.append({"type": "join_paragraphs", "paragraph": first})
            length += len(body["paragraphs"][1]["text"])
        if length >= 2:
            commands.append({"type": "delete_text", "paragraph": first, "start": 0, "end": 1})
            length -= 1
        at = min(1, length)
        commands.append({"type": "insert_text", "at": {"paragraph": first, "offset": at}, "text": "édit 🙂 <&>"})
        commands.append({"type": "split_paragraph", "at": {"paragraph": first, "offset": at + 2}})
    return commands


def frame_edits(deck):
    commands = []
    for shape in shapes(deck):
        frame = shape.get("frame")
        if shape["support"] != "editable" or not frame:
            continue
        if "move_locked" not in frame:
            commands.append({"type": "move_shape", "shape": shape["id"], "x": frame["x"] + 100000, "y": frame["y"] + 50000})
        if "resize_locked" not in frame:
            commands.append({"type": "resize_shape", "shape": shape["id"], "width": frame["width"] + 50000, "height": frame["height"] + 25000})
    return commands


def slide_edits(deck):
    slides = [slide["id"] for slide in deck["slides"]]
    commands = [{"type": "add_slide", "layout": layout["id"], "after": slides[0] if slides else None} for layout in deck["layouts"][:6]]
    if len(slides) > 1 and not deck.get("slide_order_locked"):
        commands.append({"type": "move_slide", "slide": slides[-1], "after": None})
    return commands


def variants(source, work):
    """The original and its edited copies, as (name, path)."""
    deck = inspect(source)
    original = work / f"{source.stem}.original.pptx"
    shutil.copyfile(source, original)
    yield "original", original
    plans = {"text": text_edits(deck), "frames": frame_edits(deck), "slides": slide_edits(deck)}
    plans["all"] = plans["text"] + plans["frames"] + plans["slides"]
    for name, commands in plans.items():
        out = work / f"{source.stem}.{name}.pptx"
        if not commands or not apply_accepted(source, commands, out, name):
            continue
        yield name, out
        if name != "slides":
            continue
        # Delete a slide, then edit the added slides in the written deck.
        second = inspect(out)
        ids = [slide["id"] for slide in second["slides"]]
        again = work / f"{source.stem}.slides-then-edits.pptx"
        commands = text_edits(second) + frame_edits(second)
        commands.append({"type": "delete_slide", "slide": ids[-1]})
        if apply_accepted(out, commands, again, "slides-then-edits"):
            yield "slides-then-edits", again


def restart():
    subprocess.run(["pkill", "-x", "Microsoft PowerPoint"])
    time.sleep(3)
    # A PowerPoint that has stopped answering also ignores a request to
    # quit, and every deck after it would wait out the time limit.
    subprocess.run(["pkill", "-9", "-x", "Microsoft PowerPoint"])
    time.sleep(1)


def read(path):
    """What PowerPoint reads, or the reason it did not open the deck."""
    try:
        done = subprocess.run(["osascript", "-e", READ, str(path)], capture_output=True, timeout=120)
    except subprocess.TimeoutExpired:
        return None, "PowerPoint did not answer in 120 seconds"
    # Bytes, because text mode would turn a paragraph's return into a newline.
    stdout = done.stdout.decode()
    if done.returncode != 0 or not stdout.startswith("OPENED"):
        return None, (done.stderr.decode() or stdout).strip()
    records = stdout.removesuffix("\n").split(RECORD)
    slides = int(records[0].split(FIELD)[1])
    rows = [record.split(FIELD) for record in records[1:] if record]
    return (slides, rows), None


def expected_text(body):
    """A text body as PowerPoint gives it, or None where it holds a field."""
    paragraphs = []
    for paragraph in body["paragraphs"]:
        if any(inline["kind"] in ("field", "opaque") for inline in paragraph["inlines"]):
            return None
        paragraphs.append(paragraph["text"].replace("\n", "\x0b"))
    return "\r".join(paragraphs)


def differences(deck, seen):
    slides, rows = seen
    out = []
    if slides != len(deck["slides"]):
        return [f"PowerPoint shows {slides} slides, the engine {len(deck['slides'])}"]
    by_place = {(int(row[0]), int(row[1])): row for row in rows}
    for i, slide in enumerate(deck["slides"], 1):
        count = sum(1 for place in by_place if place[0] == i)
        if count != len(slide["shapes"]):
            out.append(f"{slide['id']}: PowerPoint shows {count} shapes, the engine {len(slide['shapes'])}")
            continue
        for j, shape in enumerate(slide["shapes"], 1):
            row = by_place[(i, j)]
            frame = shape.get("frame")
            if frame and shape["kind"] != "opaque":
                read_back = [round(float(value.replace(",", ".")) * 12700) for value in row[2:6]]
                ours = [frame["x"], frame["y"], frame["width"], frame["height"]]
                if shape["kind"] == "table" and read_back[3] > ours[3]:
                    # A table's rows grow to fit their text, which the engine
                    # does not measure, so its height is the least it can be.
                    read_back[3] = ours[3]
                if any(abs(a - b) > TOLERANCE for a, b in zip(read_back, ours)):
                    out.append(f"{shape['id']}: frame {read_back} in PowerPoint, {ours} in the engine")
            body = shape.get("text")
            if body and row[6] == "1":
                ours = expected_text(body)
                if ours is not None and row[7] != ours:
                    out.append(f"{shape['id']}: text {row[7]!r} in PowerPoint, {ours!r} in the engine")
    return out


def main():
    decks = [pathlib.Path(arg).resolve() for arg in sys.argv[1:]]
    if not decks:
        decks = sorted((ROOT / "fixtures").glob("*/*.pptx"))
    if not DECKIFY.exists():
        sys.exit("build the command line first: cargo build --release -p deckify-cli")
    failed = 0
    checked = 0
    if not CONTAINER.is_dir():
        sys.exit(f"{CONTAINER} is missing: is PowerPoint installed and opened once?")
    with tempfile.TemporaryDirectory(prefix="deckify-check-", dir=CONTAINER) as work:
        for source in decks:
            print(source.relative_to(ROOT) if source.is_relative_to(ROOT) else source)
            for name, path in variants(source, pathlib.Path(work)):
                checked += 1
                seen, reason = read(path)
                if seen is None:
                    failed += 1
                    print(f"  {name}: NOT OPENED: {reason}")
                    restart()
                    continue
                found = differences(inspect(path), seen)
                if found:
                    failed += 1
                    print(f"  {name}: opened, and reads differently:")
                    for line in found[:8]:
                        print(f"    {line}")
                else:
                    print(f"  {name}: opened, {seen[0]} slides, {len(seen[1])} shapes read the same")
    print(f"{checked} decks checked, {failed} failed")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
