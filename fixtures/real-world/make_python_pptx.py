"""Write python-pptx.pptx: a deck from python-pptx's PowerPoint-authored template.

    uv run --no-project --with python-pptx==1.0.2 python make_python_pptx.py <out.pptx>
"""

import struct
import sys
import tempfile
import zlib

from pptx import Presentation
from pptx.util import Inches, Pt


def png(path):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    raw = b"\x00\xff\x00\x00" * 1
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n")
        f.write(chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0)))
        f.write(chunk(b"IDAT", zlib.compress(raw)))
        f.write(chunk(b"IEND", b""))


deck = Presentation()
deck.core_properties.title = "python-pptx fixture"

title = deck.slides.add_slide(deck.slide_layouts[0])
title.shapes.title.text = "Quarterly review"
title.placeholders[1].text = "Prepared by the fixture script"

bullets = deck.slides.add_slide(deck.slide_layouts[1])
bullets.shapes.title.text = "Summary"
body = bullets.placeholders[1].text_frame
body.text = "Revenue grew"
point = body.add_paragraph()
point.text = "Costs held"
point.level = 1
run = point.add_run()
run.text = " in every region"
run.font.bold = True
run.font.size = Pt(20)
notes = bullets.notes_slide.notes_text_frame
notes.text = "Mention the regional split."

mixed = deck.slides.add_slide(deck.slide_layouts[5])
mixed.shapes.title.text = "Details"
box = mixed.shapes.add_textbox(Inches(0.5), Inches(1.5), Inches(4), Inches(1))
box.text_frame.text = "A text box"
with tempfile.NamedTemporaryFile(suffix=".png") as image:
    png(image.name)
    mixed.shapes.add_picture(image.name, Inches(5), Inches(1.5), Inches(1), Inches(1))
table = mixed.shapes.add_table(2, 2, Inches(0.5), Inches(3), Inches(6), Inches(1.5)).table
table.cell(0, 0).text = "Region"
table.cell(0, 1).text = "Revenue"
table.cell(1, 0).text = "North"
table.cell(1, 1).text = "42"

deck.save(sys.argv[1])
