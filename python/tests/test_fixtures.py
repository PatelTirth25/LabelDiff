from pathlib import Path

from labeldiff_ingest import read_fixture


def test_reads_synthetic_fixture() -> None:
    fixture = Path(__file__).parent / "fixtures" / "sample.json"

    assert read_fixture(fixture) == {
        "name": "Example Crunchy Peanut Butter",
        "source": "fixture",
    }
