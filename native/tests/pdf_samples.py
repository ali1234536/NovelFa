"""Create optional integration fixtures using reportlab in a fresh folder."""
import sys
from pathlib import Path

from reportlab.pdfgen.canvas import Canvas

output = Path(sys.argv[1])
output.mkdir(parents=True, exist_ok=False)
for name, password in (("pages.pdf", None), ("protected.pdf", "sample-123")):
    canvas = Canvas(str(output / name), encrypt=password)
    for n in (1, 2):
        canvas.drawString(58, 740, f"PDF sample - page {n}")
        canvas.circle(247, 355, 135)
        canvas.showPage()
    canvas.save()
