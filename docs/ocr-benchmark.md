# Local OCR benchmark and review

The experiment compares Tesseract in English single-line mode with the bundled PP-OCRv4 ONNX recognition model in RapidOCR. Both read identical, manually selected crops on the local CPU. This measures recognition in known regions. Automatic panel detection, multilingual labels, and real package photography require separate measurements. [Tesseract command-line usage](https://tesseract-ocr.github.io/tessdoc/Command-Line-Usage.html) · [RapidOCR distribution](https://pypi.org/project/rapidocr-onnxruntime/1.4.4/)

## Reproduce the synthetic check

Use an isolated Python 3.13 environment with the repository package and Pillow 12.3.0. Install Tesseract 5.5.4 with English data, plus the Python packages rapidocr-onnxruntime 1.4.4 and onnxruntime 1.32.0. On Nix, the pinned package is available through `nix shell --inputs-from . nixpkgs#tesseract`. On a machine without desktop OpenCV libraries, replace the OpenCV wheel in this isolated environment with opencv-python-headless 5.1.0.95. The PP-OCR weights used here are bundled in the wheel. Inference runs locally.

```sh
python scripts/make_ocr_fixture.py data/reports/ocr/synthetic
python -m labeldiff_ingest.ocr benchmark data/reports/ocr/synthetic/manifest.json \
  --output data/reports/ocr/synthetic/benchmark.json
```

Use the same manifest format for authorized images. Each example has a unique ID, relative image filename, field, and rectangle `{x,y,width,height}` in source pixels. For benchmarking, add manually transcribed `expected` text or set it to JSON `null` for a truly ambiguous region. Candidate generation uses the crop without its expected text. Use `ingredients` or a field key such as `nutrient:protein:g:as_sold:per_100g`. For nutrients, select the value cell and record the printed unit and basis in the field key. Exactness compares decimal values or the ordered list of trimmed ingredient names, preserving case. The summary counts exact, incorrect, withheld, and ambiguous results per field and basis.

## Submit local candidates for review

1. Record the product identity, capture time and rights using the [physical capture protocol](physical-capture.md). Create a base proposal with the confirmed GTIN, pack quantity and `source_kind: "label_transcription"`, and import it with `--source physical_capture`.
2. Attach the panel image from that observation's reviewer page. Use the sanitized PNG from its private image link as the local input so crop coordinates match what reviewers see. Add the link's image UUID as `image_id` on each corresponding manifest example. If the region is visually ambiguous, set `needs_review: true` to withhold its value.
3. Extract, create a proposal with the same source record key, and import it into the review queue. Use distinct checkpoint directories for the base proposal and each revised file.

```sh
python -m labeldiff_ingest.ocr extract data/physical-captures/example/manifest.json \
  --engine ppocr --output data/physical-captures/example/extraction.json
python -m labeldiff_ingest.ocr propose data/physical-captures/example/base.json \
  data/physical-captures/example/extraction.json --output data/physical-captures/example/proposal.jsonl
uv run --locked --project python python -m labeldiff_ingest.import_cli \
  data/physical-captures/example/proposal.jsonl --source physical_capture \
  --checkpoint data/physical-captures/example/import-ocr
```

The reviewer sees the raw OCR text, confidence, image ID, crop and normalized claim. Approve a value after reading the crop. If the result is wrong, record a rejection or flag missing evidence. To submit a revised transcription, pass `--edits path/to/edits.json` to `propose`. The edit file maps a field key to an object such as `{"value":"28 g","reason":"Checked the decimal against the crop"}`. The revision retains the raw OCR text and edit note. Approval records the reviewer and reason. Use the existing correction decision if an earlier accepted transcription needs replacement.

The numeric parser withholds unrecognized units, spaced digits, decimal commas and other unparseable text when they survive OCR. OCR can also turn an ambiguous image into a plausible value with high confidence. The crop remains necessary for the review.
