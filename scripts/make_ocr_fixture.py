"""Create a synthetic labeled image for the local OCR benchmark."""

import argparse
import json
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    protein = "nutrient:protein:g:as_sold:per_100g"
    sodium = "nutrient:sodium:mg:as_sold:per_serving"
    examples = [
        ("protein-clean", protein, "28.00 g", "28.00", 0),
        ("protein-decimal", protein, "0.8 g", "0.8", 0),
        ("protein-soft", protein, "8.0 g", "8.0", 1.6),
        ("protein-low-contrast", protein, "3.2 g", "3.2", 0.8),
        ("sodium-clean", sodium, "120 mg", "120", 0),
        ("sodium-ambiguous-spacing", sodium, "9 7 mg", None, 0),
        ("sodium-ambiguous-comma", sodium, "28,1 mg", None, 0),
        ("ingredients", "ingredients", "Roasted peanuts, salt", "Roasted peanuts, salt", 0),
    ]
    font = ImageFont.load_default(size=46)
    width, height = 560, 76
    sheet = Image.new("RGB", (width, len(examples) * height), "white")
    manifest = []
    for index, (identifier, field, printed, expected, blur) in enumerate(examples):
        crop = Image.new("RGB", (width, height), "white")
        ImageDraw.Draw(crop).text((18, 7), printed, fill="#777777" if blur == 0.8 else "black", font=font)
        if blur:
            crop = crop.filter(ImageFilter.GaussianBlur(blur))
        y = height * index
        sheet.paste(crop, (0, y))
        manifest.append({"id": identifier, "field": field, "expected": expected, "image": "synthetic.png",
                         "crop": {"x": 0, "y": y, "width": width, "height": height}})
    sheet.save(args.output / "synthetic.png")
    (args.output / "manifest.json").write_text(json.dumps({"examples": manifest}, indent=2) + "\n")


if __name__ == "__main__":
    main()
