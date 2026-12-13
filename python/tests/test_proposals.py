import json
from pathlib import Path

import pytest
from jsonschema import ValidationError

from labeldiff_ingest.proposals import parse_proposal

FIXTURES = Path(__file__).resolve().parents[2] / "contracts" / "fixtures"


def test_shared_valid_proposal():
    proposal = parse_proposal((FIXTURES / "proposal-valid.json").read_text())
    assert proposal["gtin"] == "01020304"
    assert proposal["nutrients"][0]["value"] == "28.00"


def test_shared_invalid_proposal():
    with pytest.raises(ValidationError) as error:
        parse_proposal((FIXTURES / "proposal-invalid.json").read_text())
    assert list(error.value.absolute_path) == ["nutrients", 0, "value"]


def test_requires_a_timestamp_with_an_offset():
    proposal = json.loads((FIXTURES / "proposal-valid.json").read_text())
    proposal["retrieved_at"] = "2026-12-12T05:00:00"
    with pytest.raises(ValidationError) as error:
        parse_proposal(json.dumps(proposal))
    assert list(error.value.absolute_path) == ["retrieved_at"]
