import json
from pathlib import Path

import pytest

from labeldiff_ingest.ocr import field_value, proposal

PROTEIN = "nutrient:protein:g:as_sold:per_100g"
ROOT = Path(__file__).resolve().parents[2]


@pytest.mark.parametrize("text", ["2 8 g", "2,8 g", "O.8 g", "28 mg", "28 g 40", "4..2"])
def test_ambiguous_values_are_withheld(text):
    assert field_value(PROTEIN, text) is None


def test_edited_proposal_keeps_original_ocr_and_creates_new_revision():
    base = json.loads((ROOT / "contracts/fixtures/proposal-valid.json").read_text())
    candidate = {
        "image_id": "9a9cb26d-f5d3-4761-b549-5ef7baf70f88",
        "field": PROTEIN, "raw_text": "2 8 g", "engine": "synthetic",
        "confidence": 70, "ambiguous": True,
        "crop": {"x": 0, "y": 0, "width": 300, "height": 90},
    }
    rows = [{"candidate": candidate, "value": "28"}]
    extracted = proposal(base, rows, {})
    assert extracted["nutrients"] == []
    assert extracted["ocr_candidates"][0]["ambiguous"]
    visually_ambiguous = proposal(base, [{"candidate": {**candidate, "raw_text": "28 g"}}], {})
    assert visually_ambiguous["nutrients"] == []
    corrected = proposal(base, rows, {PROTEIN: {"value": "28.00 g", "reason": "Confirmed the crop"}})
    assert corrected["ocr_candidates"][0]["raw_text"] == "2 8 g"
    assert corrected["ocr_candidates"][0]["edit_note"] == "Confirmed the crop"
    assert corrected["nutrients"][0]["value"] == "28"
    assert extracted["source_revision"] != corrected["source_revision"]
    with pytest.raises(ValueError, match="one crop per field"):
        proposal(base, rows * 2, {})
