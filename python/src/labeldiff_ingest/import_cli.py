"""Submit proposal JSONL to the local LabelDiff API."""

import argparse
import fcntl
import hashlib
import http.client
import ipaddress
import json
import os
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
from pathlib import Path
from tempfile import NamedTemporaryFile

from .off_adapter import json_line
from .off_snapshot import SOURCE_KEY

LIMIT = 256 * 1024
RUNS = "/internal/v1/import-runs"
COUNTS = ("recorded", "duplicate", "rejected", "quarantined")


class ImportFailure(ValueError):
    pass


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


class Api:
    def __init__(self, origin, token):
        parts = urllib.parse.urlsplit(origin)
        try:
            allowed = ipaddress.ip_address(parts.hostname).is_loopback
        except ValueError:
            allowed = parts.hostname == "localhost"
        if (not allowed or parts.scheme not in {"http", "https"} or parts.username is not None
                or parts.path not in {"", "/"} or parts.query or parts.fragment):
            raise ImportFailure("Use a loopback API origin, such as http://127.0.0.1:8080")
        self.origin = origin.rstrip("/")
        self.token = token
        self.client = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())

    def post(self, path, body):
        # Every operation here has a stable run or batch identifier and server-side replay semantics.
        request = urllib.request.Request(self.origin + path, data=body, method="POST", headers={
            "Authorization": f"Bearer {self.token}", "Content-Type": "application/json",
        })
        for attempt in range(3):
            try:
                with self.client.open(request, timeout=15) as response:
                    return json.loads(response.read(1024 * 1024))
            except urllib.error.HTTPError as error:
                with error:
                    if error.code not in {429, 502, 503, 504}:
                        try:
                            code = json.loads(error.read(8192)).get("code", "http_error")
                        except (ValueError, AttributeError):
                            code = "http_error"
                        raise ImportFailure(f"Import API returned HTTP {error.code} ({code})") from None
            except (urllib.error.URLError, TimeoutError, ConnectionError, http.client.IncompleteRead):
                pass
            if attempt < 2:
                time.sleep(2 ** attempt)
        raise ImportFailure("Import API unavailable. Run the same command to resume.")


def write_json(path, value):
    with NamedTemporaryFile(mode="w", encoding="utf-8", dir=path.parent, delete=False) as stream:
        temp = Path(stream.name)
        try:
            stream.write(json_line(value) + "\n")
            stream.flush()
            os.fsync(stream.fileno())
            temp.replace(path)
        finally:
            temp.unlink(missing_ok=True)


def batches(stream, run_id):
    lines, rows, size, number = [], [], 0, 0
    # UUID length is fixed. Include the complete JSON envelope in byte accounting.
    overhead = len(b'{"batch_id":"00000000-0000-0000-0000-000000000000","proposals":[]}')
    for line_number, raw in enumerate(stream, 1):
        try:
            row = json.loads(raw)
            encoded = json.dumps(row, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()
        except ValueError:
            raise ImportFailure(f"Invalid JSON at proposal line {line_number}") from None
        if len(encoded) + overhead > LIMIT:
            raise ImportFailure(f"Proposal line {line_number} exceeds the API body limit")
        if rows and (len(rows) == 100 or overhead + size + 1 + len(encoded) > LIMIT):
            yield uuid.uuid5(run_id, str(number)), lines, rows
            number += 1
            lines, rows, size = [], [], 0
        size += len(encoded) + bool(rows)
        lines.append((line_number, row.get("source_key"), row.get("raw_record_ref"))
                     if isinstance(row, dict) else (line_number, None, None))
        rows.append(encoded)
    if rows:
        yield uuid.uuid5(run_id, str(number)), lines, rows


def ingest(api, source, state, *, source_key=SOURCE_KEY, source_name="Open Food Facts"):
    state.mkdir(parents=True, exist_ok=True, mode=0o700)
    with (state / "lock").open("a") as lock, source.open("rb") as stream:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise ImportFailure("This checkpoint is already in use") from None
        identity = {"origin": api.origin, "sha256": hashlib.file_digest(stream, "sha256").hexdigest(),
                    "source": source_key, "format": 1}
        stream.seek(0)
        manifest_path = state / "run.json"
        if manifest_path.exists():
            manifest = json.loads(manifest_path.read_text())
            if any(manifest[key] != value for key, value in identity.items()):
                raise ImportFailure("Input or API origin changed. Use a fresh checkpoint directory.")
        else:
            manifest = {**identity, "run_id": str(uuid.uuid4())}
            write_json(manifest_path, manifest)
        run_id = uuid.UUID(manifest["run_id"])
        api.post(RUNS, json_line({"run_id": str(run_id), "source": source_key,
                                  "source_name": source_name}).encode())
        expected = dict.fromkeys(COUNTS, 0)
        for batch, lines, rows in batches(stream, run_id):
            receipt_path = state / f"{batch}.json"
            if receipt_path.exists():
                receipt = json.loads(receipt_path.read_text())
            else:
                body = b'{"batch_id":"' + str(batch).encode() + b'","proposals":[' + b','.join(rows) + b']}'
                response = api.post(f"{RUNS}/{run_id}/batches", body)
                if response["batch_id"] != str(batch) or response["run_id"] != str(run_id):
                    raise ImportFailure("API returned a receipt for a different batch")
                issues = []
                counts = dict.fromkeys(COUNTS, 0)
                for index, result in enumerate(response["rows"]):
                    status = result["status"]
                    if result["index"] != index or index >= len(lines) or status not in counts:
                        raise ImportFailure("API returned an invalid row receipt")
                    counts[status] += 1
                    if status in {"rejected", "quarantined"}:
                        number, key, ref = lines[index]
                        issues.append({"line": number, "source_key": key, "raw_record_ref": ref, **result})
                if len(response["rows"]) != len(lines) or response["counts"] != counts:
                    raise ImportFailure("API receipt counts do not reconcile")
                receipt = {"counts": response["counts"], "issues": issues}
                write_json(receipt_path, receipt)
            for key in COUNTS:
                expected[key] += receipt["counts"][key]
        report = api.post(f"{RUNS}/{run_id}/finish", b"")
        if report["counts"] != expected:
            raise ImportFailure("Run totals differ from the local checkpoint")
        write_json(state / "report.json", report)
        return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("proposals", type=Path)
    parser.add_argument("--checkpoint", type=Path, required=True)
    parser.add_argument("--origin", default="http://127.0.0.1:8080")
    parser.add_argument("--source", choices=[SOURCE_KEY, "physical_capture"], default=SOURCE_KEY)
    args = parser.parse_args()
    token = os.environ.get("INTERNAL_IMPORT_TOKEN")
    if not token:
        parser.exit(1, "Set INTERNAL_IMPORT_TOKEN for the local import API.\n")
    try:
        source_name = {"physical_capture": "Physical label capture", SOURCE_KEY: "Open Food Facts"}[args.source]
        report = ingest(Api(args.origin, token), args.proposals, args.checkpoint,
                        source_key=args.source, source_name=source_name)
    except (ImportFailure, OSError, ValueError, KeyError, TypeError) as error:
        parser.exit(1, f"Import: {error}\n")
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
