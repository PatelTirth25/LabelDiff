import json
import uuid

import pytest

from labeldiff_ingest.import_cli import COUNTS, LIMIT, RUNS, Api, ImportFailure, batches, ingest


def test_resume_after_lost_receipt_and_report_source_row(tmp_path):
    source = tmp_path / "proposals.jsonl"
    source.write_text('{"source_key":"row","raw_record_ref":"fixture/row"}\n' * 101)
    state = tmp_path / "checkpoint"

    class FixtureApi:
        origin = "http://127.0.0.1:8080"
        receipts = {}
        submissions = []

        def post(self, path, body):
            if path == RUNS:
                self.run_id = json.loads(body)["run_id"]
                return {"run_id": self.run_id}
            if path.endswith("/finish"):
                counts = {key: sum(receipt["counts"][key] for receipt in self.receipts.values()) for key in COUNTS}
                return {"run_id": self.run_id, "counts": counts}
            request = json.loads(body)
            batch_id = request["batch_id"]
            self.submissions.append((batch_id, body))
            if batch_id in self.receipts:
                return self.receipts[batch_id]
            count = len(request["proposals"])
            status = "rejected" if count == 1 else "recorded"
            receipt = {
                "run_id": self.run_id, "batch_id": batch_id,
                "counts": {key: count if key == status else 0 for key in COUNTS},
                "rows": [{"index": i, "status": status, "code": "fixture"} for i in range(count)],
            }
            self.receipts[batch_id] = receipt
            if status == "rejected":
                raise ImportFailure("Connection lost after commit")
            return receipt

    api = FixtureApi()
    with pytest.raises(ImportFailure, match="after commit"):
        ingest(api, source, state)
    assert ingest(api, source, state)["counts"] == {
        "recorded": 100, "rejected": 1, "duplicate": 0, "quarantined": 0,
    }
    assert len(api.submissions) == 3 and api.submissions[1] == api.submissions[2]
    batch_id = api.submissions[1][0]
    issue, = json.loads((state / f"{batch_id}.json").read_text())["issues"]
    assert (issue["line"], issue["source_key"], issue["raw_record_ref"]) == (101, "row", "fixture/row")
    source.write_text("{}\n")
    with pytest.raises(ImportFailure, match="Input or API origin changed"):
        ingest(api, source, state)


def test_byte_bounded_batches_and_input_errors():
    run = uuid.uuid4()
    half = json.dumps({"value": "a" * (LIMIT // 2)}).encode()
    assert [len(rows) for _, _, rows in batches([half, half], run)] == [1, 1]
    with pytest.raises(ImportFailure, match="line 1 exceeds"):
        list(batches([b'"' + b"a" * LIMIT + b'"'], run))
    with pytest.raises(ImportFailure, match="Invalid JSON at proposal line 2"):
        list(batches([b"{}", b"invalid"], run))
    with pytest.raises(ImportFailure, match="loopback API origin"):
        Api("https://example.org", "fixture-token")
