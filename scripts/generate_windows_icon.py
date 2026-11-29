from pathlib import Path

from PIL import Image


ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "icons" / "tray_blob.png"
DESTINATION = ROOT / "icons" / "icon.ico"
SIZES = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)


with Image.open(SOURCE) as source:
    source.convert("RGBA").save(DESTINATION, format="ICO", sizes=[(size, size) for size in SIZES])
