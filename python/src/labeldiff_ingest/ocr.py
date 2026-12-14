"""Recognize local label crops and prepare candidates for human review."""

import argparse
import csv
import hashlib
import io
import json
import os
import re
import statistics
import subprocess
import time
from collections import defaultdict
from decimal import Decimal
from importlib.metadata import version
from pathlib import Path

from .proposals import parse_proposal

NUTRIENT = re.compile(r"nutrient:([a-z0-9_]{1,64}):(g|mg|kj|kcal):(as_sold|as_prepared):(per_100g|per_100ml|per_serving)")
ENGINES = ("tesseract", "ppocr")


def field_value(field, text):
    text = " ".join(text.split())
    if field == "ingredients":
        if not text or any(char in text for char in ";()[]"):
            return None
        pieces = [part.strip() for part in text.split(",")]
        return pieces if all(pieces) else None
    nutrient = NUTRIENT.fullmatch(field)
    if not nutrient:
        raise ValueError(f"Unsupported OCR field {field}")
    unit = nutrient[2]
    # A crop contains one value cell. Extra tokens, decimal commas, and ambiguous glyphs
    # require inspection against the image before they can become proposed numbers.
    match = re.fullmatch(rf"([0-9]{{1,12}}(?:\.[0-9]{{1,12}})?)(?: ?{unit})?", text, re.IGNORECASE)
    return format(Decimal(match[1]).normalize(), "f") if match else None


def tesseract(crop):
    result = subprocess.run(
        ["tesseract", "stdin", "stdout", "-l", "eng", "--psm", "7", "tsv"],
        input=crop, capture_output=True, check=True, timeout=30,
        env={**os.environ, "OMP_THREAD_LIMIT": "1"},
    )
    words = [row for row in csv.DictReader(io.StringIO(result.stdout.decode()), delimiter="\t")
             if row["text"] and float(row["conf"]) >= 0]
    text = " ".join(row["text"] for row in words)
    confidence = round(statistics.mean(float(row["conf"]) for row in words)) if words else None
    return text, confidence


def load_engine(engine):
    if engine == "tesseract":
        release = subprocess.check_output(["tesseract", "--version"], text=True).splitlines()[0]
        return tesseract, release
    import onnxruntime
    from rapidocr_onnxruntime import RapidOCR

    onnxruntime.disable_telemetry_events()
    model = RapidOCR(intra_op_num_threads=1, inter_op_num_threads=1)

    def recognize(crop):
        result, _ = model(crop, use_det=False, use_cls=False, use_rec=True)
        if not result:
            return "", None
        text, score = result[0]
        return text, round(float(score) * 100)

    release = f"rapidocr-onnxruntime {version('rapidocr-onnxruntime')}"
    return recognize, release


def prepare_crops(manifest):
    from PIL import Image

    subject = json.loads(manifest.read_text())
    examples = subject["examples"]
    if not examples or not isinstance(examples, list):
        raise ValueError("Provide at least one labeled crop")
    inputs = []
    ids = set()
    root = manifest.parent.resolve()
    for sample in examples:
        if sample["id"] in ids:
            raise ValueError(f"Duplicate crop ID {sample['id']}")
        ids.add(sample["id"])
        source = (root / sample["image"]).resolve()
        if not source.is_relative_to(root):
            raise ValueError("Image paths must resolve inside the manifest directory")
        rectangle = sample["crop"]
        x, y, width, height = [rectangle[key] for key in ("x", "y", "width", "height")]
        if any(type(value) is not int for value in [x, y, width, height]):
            raise ValueError("Crop coordinates must be integers")
        with Image.open(source, formats=["PNG", "JPEG"]) as image:
            if (image.width > 6000 or image.height > 6000 or image.width * image.height > 12_000_000
                    or x < 0 or y < 0 or width < 1 or height < 1
                    or x + width > image.width or y + height > image.height):
                raise ValueError(f"Invalid image or crop bounds for {sample['id']}")
            cropped = image.crop((x, y, x + width, y + height)).convert("RGB")
            buffer = io.BytesIO()
            cropped.save(buffer, "PNG")
            inputs.append((sample, buffer.getvalue()))
    return inputs


def run_engine(engine, inputs):
    started = time.perf_counter()
    recognize, release = load_engine(engine)
    setup = time.perf_counter() - started
    results = []
    for sample, crop in inputs:
        started = time.perf_counter()
        text, confidence = recognize(crop)
        elapsed = time.perf_counter() - started
        value = None if sample.get("needs_review") is True else field_value(sample["field"], text)
        candidate = {
            "field": sample["field"], "engine": release, "raw_text": text,
            "confidence": confidence, "ambiguous": value is None, "crop": sample["crop"],
        }
        if "image_id" in sample:
            candidate["image_id"] = sample["image_id"]
        results.append({"id": sample["id"], "image": sample["image"], "candidate": candidate,
                        "value": value, "latency_ms": round(elapsed * 1000, 2)})
    return {"engine": release, "setup_ms": round(setup * 1000, 2), "results": results}


def benchmark(inputs):
    expected = {}
    for sample, _ in inputs:
        truth = sample["expected"]
        value = None if truth is None else field_value(sample["field"], truth)
        if truth is not None and value is None:
            raise ValueError(f"Invalid manual transcription for {sample['id']}")
        expected[sample["id"]] = value
    reports = {}
    for engine in ENGINES:
        report = run_engine(engine, inputs)
        counts = defaultdict(lambda: dict(exact=0, incorrect=0, withheld=0, ambiguous_flagged=0, unsafe_value=0))
        for row in report["results"]:
            truth = expected[row["id"]]
            predicted = row["value"]
            if truth is None:
                outcome = "ambiguous_flagged" if predicted is None else "unsafe_value"
            elif predicted is None:
                outcome = "withheld"
            else:
                outcome = "exact" if predicted == truth else "incorrect"
            counts[row["candidate"]["field"]][outcome] += 1
            row.update(expected=truth, outcome=outcome)
        report["median_latency_ms"] = statistics.median(row["latency_ms"] for row in report["results"])
        report["fields"] = dict(counts)
        reports[engine] = report
    return reports


def proposal(base, results, edits):
    base = parse_proposal(json.dumps(base))
    if base["source_kind"] != "label_transcription":
        raise ValueError("OCR requires a physical label transcription")
    if not results or len(results) > 64:
        raise ValueError("Provide between 1 and 64 candidates for one observation")
    fields = [row["candidate"]["field"] for row in results]
    if len(fields) != len(set(fields)) or set(edits) - set(fields):
        raise ValueError("Expected one crop per field and edits for those fields only")
    candidates = []
    nutrients = base.get("nutrients") or []
    for row in results:
        candidate = dict(row["candidate"])
        field = candidate["field"]
        value = None if candidate["ambiguous"] else field_value(field, candidate["raw_text"])
        candidate["ambiguous"] = value is None
        if field in edits:
            edit = edits[field]
            value = field_value(field, edit["value"])
            if value is None or not edit["reason"].strip():
                raise ValueError(f"Give a legible corrected value and reason for {field}")
            candidate["edit_note"] = edit["reason"].strip()
        if field == "ingredients":
            base["ingredients"] = value
        else:
            code, unit, preparation, reference = NUTRIENT.fullmatch(field).groups()
            basis = {"preparation": preparation, "reference": reference}
            comparable_units = {"g", "mg"} if unit in {"g", "mg"} else {unit}
            nutrients = [claim for claim in nutrients if not (claim["code"].strip().lower() == code
                         and claim["unit"] in comparable_units and claim["basis"] == basis)]
            if value is not None:
                nutrients.append({"code": code, "unit": unit, "basis": basis, "value": value})
        candidates.append(candidate)
    base["nutrients"] = nutrients
    base["ocr_candidates"] = candidates
    base.pop("source_revision", None)
    revision = json.dumps({k: v for k, v in base.items() if k != "retrieved_at"}, sort_keys=True)
    base["source_revision"] = "ocr-" + hashlib.sha256(revision.encode()).hexdigest()
    return parse_proposal(json.dumps(base))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("benchmark", "extract"):
        command = commands.add_parser(name)
        command.add_argument("manifest", type=Path)
        command.add_argument("--output", type=Path, required=True)
        if name == "extract":
            command.add_argument("--engine", choices=ENGINES, default="tesseract")
    propose = commands.add_parser("propose")
    propose.add_argument("base", type=Path)
    propose.add_argument("extraction", type=Path)
    propose.add_argument("--edits", type=Path)
    propose.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    try:
        if args.command == "propose":
            edits = json.loads(args.edits.read_text()) if args.edits else {}
            data = proposal(json.loads(args.base.read_text()), json.loads(args.extraction.read_text())["results"], edits)
            output = json.dumps(data, ensure_ascii=False)
        else:
            inputs = prepare_crops(args.manifest)
            data = benchmark(inputs) if args.command == "benchmark" else run_engine(args.engine, inputs)
            output = json.dumps(data, ensure_ascii=False, indent=2)
        args.output.write_text(output + "\n", encoding="utf-8")
    except (OSError, ValueError, KeyError, TypeError, ImportError, subprocess.SubprocessError) as error:
        parser.exit(1, f"OCR: {error}\n")


if __name__ == "__main__":
    main()
