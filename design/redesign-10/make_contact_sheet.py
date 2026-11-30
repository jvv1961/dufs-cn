from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

root = Path(__file__).resolve().parent
items = [
    ("01-clarity.png", "01  CLARITY"),
    ("02-graphite.png", "02  GRAPHITE"),
    ("03-field.png", "03  FIELD"),
    ("04-iris.png", "04  IRIS"),
    ("05-sol.png", "05  SOL"),
    ("06-alloy.png", "06  ALLOY"),
    ("07-abyss.png", "07  ABYSS"),
    ("08-folio.png", "08  FOLIO"),
    ("09-signal.png", "09  SIGNAL"),
    ("10-cloud.png", "10  CLOUD"),
]
thumb_w, thumb_h = 620, 388
margin, gap, label_h = 24, 22, 34
sheet_w = margin * 2 + thumb_w * 2 + gap
sheet_h = margin * 2 + (thumb_h + label_h) * 5 + gap * 4
sheet = Image.new("RGB", (sheet_w, sheet_h), "#e9edf2")
draw = ImageDraw.Draw(sheet)
font = ImageFont.load_default(size=18)
for index, (filename, label) in enumerate(items):
    col, row = index % 2, index // 2
    x = margin + col * (thumb_w + gap)
    y = margin + row * (thumb_h + label_h + gap)
    draw.text((x + 2, y + 5), label, fill="#263448", font=font)
    image = Image.open(root / filename).convert("RGB")
    image = image.resize((thumb_w, thumb_h), Image.Resampling.LANCZOS)
    sheet.paste(image, (x, y + label_h))
sheet.save(root / "00-contact-sheet.jpg", quality=91, optimize=True)
print(root / "00-contact-sheet.jpg")
