"""Read a single versioned proposal from a JSONL source."""

import json
from functools import cache
from importlib.resources import files

from jsonschema import Draft202012Validator


@cache
def _validator() -> Draft202012Validator:
    schema = json.loads(
        files("labeldiff_ingest").joinpath("proposal-v1.schema.json").read_text(encoding="utf-8")
    )
    Draft202012Validator.check_schema(schema)
    return Draft202012Validator(schema, format_checker=Draft202012Validator.FORMAT_CHECKER)


def _reject_non_json_number(value: str) -> None:
    raise ValueError(f"Invalid JSON number constant: {value}")


def parse_proposal(line: str) -> dict:
    """Validate the wire shape and keep the original proposal fields."""
    proposal = json.loads(line, parse_constant=_reject_non_json_number)
    _validator().validate(proposal)
    return proposal
