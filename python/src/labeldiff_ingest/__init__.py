"""Local fixture tools for LabelDiff ingestion."""

import json
from pathlib import Path


def read_fixture(path: Path) -> object:
    """Read a JSON fixture from disk."""
    return json.loads(path.read_text(encoding="utf-8"))
