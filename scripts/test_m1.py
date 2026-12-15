"""Exercise the M1 milestone against private, disposable PostgreSQL."""

import json
import os
import re
import secrets
import shlex
import struct
import subprocess
import tempfile
import time
import zlib
from copy import deepcopy
from contextlib import contextmanager
from decimal import Decimal
from pathlib import Path
from urllib.error import HTTPError
from urllib.parse import urlencode
from urllib.request import ProxyHandler, Request, build_opener

from labeldiff_ingest.ocr import proposal as ocr_proposal
from labeldiff_ingest.proposals import parse_proposal

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "contracts" / "fixtures"
IMPORTS = "/internal/v1/import-runs"
REVIEW = "/admin/v1/review-tasks"
SESSION = "/admin/v1/session"
PRODUCTS = "/v1/products"
LABELS = "/admin/v1/label-reviews"
RUN_ID = "de000001-1111-4111-8111-111111111111"
BATCH_ID = "de000002-1111-4111-8111-111111111111"
RETRY_BATCH_ID = "de000003-1111-4111-8111-111111111111"
SMALL_GTIN = "01020304"
LARGE_GTIN = "001234500014"


class Api:
    def __init__(self, origin, import_token, reviewer_token):
        self.origin = origin
        self.tokens = {"import": import_token, "reviewer": reviewer_token}
        self.client = build_opener(ProxyHandler({}))

    def request(self, path, *, expected=200, body=None, role=None, method=None, headers=None, return_headers=False):
        headers = {"Accept": "application/json", **(headers or {})}
        if role:
            headers["Authorization"] = f"Bearer {self.tokens[role]}"
        payload = None
        if isinstance(body, bytes):
            payload = body
        elif body is not None:
            headers["Content-Type"] = "application/json"
            payload = json.dumps(body).encode()
        request = Request(self.origin + path, data=payload, headers=headers, method=method)
        try:
            response = self.client.open(request, timeout=10)
        except HTTPError as error:
            response = error
        with response:
            if response.status == expected == 204:
                return response.headers
            if expected == response.status == 200 and response.headers.get_content_type().startswith("image/"):
                return response.read()
            value = json.load(response)
            assert response.status == expected, (path, expected, response.status, value)
            return (value, response.headers) if return_headers else value

    def decide(self, task, action, reason, *, expected=200, role="reviewer", **fields):
        return self.request(
            f"{REVIEW}/{task}/decision", role=role, expected=expected,
            body={"action": action, "reason": reason, **fields},
        )


def proposals():
    original = parse_proposal((FIXTURES / "proposal-valid.json").read_text(encoding="utf-8"))
    original["category"] = "peanut_butter"

    def row(revision, **overrides):
        return parse_proposal(json.dumps({**deepcopy(original), "source_revision": revision, **overrides}))

    return [
        row("original"),
        row("large", source_key="synthetic-spread-large", gtin=LARGE_GTIN, quantity_raw="1 kg"),
        row("rejected", ingredients=["Private rejected text"]),
        row("partial", ingredients=None),
        row("corrected", ingredients=["Roasted peanuts", "Sea salt"]),
        row("alternate", ingredients=["Roasted peanuts", "Sea salt", "Sugar"]),
        row("conflicting", source_key="synthetic-dispute", quantity_raw="1 kg"),
    ]


def catalog_state(api, small, older, corrected, alternate):
    search = f"{PRODUCTS}?query=Peanut+Butter&category=peanut_butter"
    first = api.request(search + "&limit=1")
    second = api.request(search + "&" + urlencode({"limit": 1, "cursor": first["next_cursor"]}))
    ids = {first["products"][0]["id"], second["products"][0]["id"]}
    assert len(ids) == 2 and second["next_cursor"] is None
    results = api.request(search)["products"]
    assert {product["id"] for product in results} == ids
    for term in ("Groundnut Butter", "Peenut Butter"):
        assert {product["id"] for product in api.request(f"{PRODUCTS}?" + urlencode({
            "query": term, "category": "peanut_butter",
        }))["products"]} == ids
    assert api.request(f"{PRODUCTS}?query=unrelated+keyword")["products"] == []
    assert api.request(f"{PRODUCTS}?category=protein_bars")["products"] == []
    assert api.request(f"{PRODUCTS}?cursor=invalid", expected=400)["code"] == "invalid_cursor"
    assert api.request(f"{PRODUCTS}?limit=101", expected=400)["code"] == "invalid_limit"
    assert api.request(f"{PRODUCTS}/by-gtin/01020305", expected=400)["code"] == "invalid_gtin_check_digit"

    item = api.request(f"{PRODUCTS}/{small}")
    assert item["ambiguous"] is True
    history = api.request(f"{PRODUCTS}/{small}/versions")["versions"]
    assert {version["id"] for version in history} == {older, corrected, alternate}
    assert {version["id"] for version in api.request(
        f"{PRODUCTS}/{small}/versions?active_only=true"
    )["versions"]} == {corrected, alternate}
    page = api.request(f"{PRODUCTS}/{small}/versions?limit=1")
    rest = api.request(f"{PRODUCTS}/{small}/versions?" + urlencode({"cursor": page["next_cursor"]}))
    assert [version["id"] for version in page["versions"] + rest["versions"]] == [version["id"] for version in history]
    assert rest["next_cursor"] is None
    assert api.request(f"{PRODUCTS}/{small}/versions?cursor=bad", expected=400)["code"] == "invalid_cursor"

    before = api.request(f"{PRODUCTS}/{small}/versions/{older}")
    after = api.request(f"{PRODUCTS}/{small}/versions/{corrected}")
    assert before["version"]["active"] is False
    assert after["version"]["active"] is True and after["version"]["corrects"] == [older]
    assert before["version"]["sources"][0]["observed_on"] == "2026-12-11"
    assert before["version"]["sources"][0]["observed_at"] is None
    for public in (results, history, before, after):
        payload = json.dumps(public)
        assert "synthetic/" not in payload and "Private rejected text" not in payload

    return {
        "published_pack_sizes_g": sorted(int(Decimal(product["each_amount"])) for product in results),
        "ingredients_before_correction": before["snapshot"]["claims"]["ingredients"],
        "ingredients_after_correction": after["snapshot"]["claims"]["ingredients"],
        "active_small_pack_versions": item["active_versions"],
        "published_source": before["version"]["sources"][0]["name"],
    }


def fixture_png():
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0))
            + chunk(b"tEXt", b"Comment\x00Synthetic private metadata" + b" " * (12 * 1024))
            + chunk(b"IDAT", zlib.compress(b"\x00\xff\xea\x90")) + chunk(b"IEND", b""))


def exercise_images(api, observation, other, evidence_dir):
    png = fixture_png()
    upload = f"{LABELS}/{observation}/images/panels/front"
    headers = {"Content-Type": "image/png"}
    api.request(upload, method="PUT", headers=headers, body=png, role="import", expected=401)
    api.request(upload, method="PUT", headers=headers, body=b"bad", role="reviewer", expected=400)
    api.request(upload, method="PUT", headers=headers, body=bytes(5 * 1024 * 1024 + 1), role="reviewer", expected=413)
    image = api.request(upload, method="PUT", headers=headers, body=png, role="reviewer")["id"]
    assert api.request(upload, method="PUT", headers=headers, body=png, role="reviewer")["id"] == image
    other_image = api.request(f"{LABELS}/{other}/images/panels/front",
                              method="PUT", headers=headers, body=png, role="reviewer")["id"]
    assert other_image != image
    assert sorted(path.suffix for path in evidence_dir.iterdir()) == [".jpg", ".png"]
    private = f"{LABELS}/{observation}/images/{image}"
    public = f"/v1/evidence/{image}/preview"
    publication = f"{private}/publication"
    approve = {"approved": True, "reason": "Synthetic image cleared for preview"}
    api.request(private, expected=401)
    api.request(f"{LABELS}/{other}/images/{image}", role="reviewer", expected=404)
    assert b"Synthetic private metadata" not in api.request(private, role="reviewer")
    api.request(public, expected=404)
    api.request(publication, method="PUT", body=approve, role="reviewer", expected=409)
    api.decide(observation, "accept", "Separate larger pack")
    api.request(public, expected=404)
    api.request(publication, method="PUT", body=approve, role="reviewer", expected=204)
    assert api.request(public).startswith(b"\xff\xd8")
    api.request(f"/v1/evidence/{other_image}/preview", expected=404)
    details = api.request(f"{LABELS}/{observation}", role="reviewer")
    assert details["images"][0]["public"] is True
    api.request(publication, method="PUT", body={"approved": False, "reason": "Revoke fixture preview"},
                role="reviewer", expected=204)
    api.request(public, expected=404)
    assert api.request(private, role="reviewer").startswith(b"\x89PNG")


def exercise_ocr(api):
    run = "de000004-1111-4111-8111-111111111111"
    api.request(IMPORTS, role="import", body={"run_id": run, "source": "synthetic-physical-capture",
                "source_name": "Synthetic physical labels"})
    base = {**proposals()[0], "gtin": "12345670", "source_key": "synthetic-ocr",
            "ingredients": None, "nutrients": [], "evidence_refs": []}

    def record(index, *proposals_to_import):
        return api.request(f"{IMPORTS}/{run}/batches", role="import", body={
            "batch_id": f"de000004-1111-4111-8111-{index:012d}", "proposals": proposals_to_import,
        })["rows"]

    seed = record(1, base)[0]["observation_id"]
    other = record(2, {**base, "source_key": "synthetic-other-capture"})[0]["observation_id"]
    image = api.request(f"{LABELS}/{seed}/images/panels/nutrition", method="PUT", role="reviewer",
                        headers={"Content-Type": "image/png"}, body=fixture_png())["id"]
    field = "nutrient:protein:g:as_sold:per_100g"
    candidate = {"image_id": image, "field": field, "engine": "Synthetic OCR",
                 "raw_text": "18 g", "confidence": 87, "ambiguous": False,
                 "crop": {"x": 0, "y": 0, "width": 1, "height": 1}}
    wrong = ocr_proposal(base, [{"candidate": candidate}], {})
    unlinked = ocr_proposal({**base, "source_key": "synthetic-other-capture"}, [{"candidate": candidate}], {})
    correct = ocr_proposal(base, [{"candidate": {**candidate, "raw_text": "28 g"}}], {})
    rows = record(3, wrong, unlinked, correct)
    assert [row["status"] for row in rows] == ["recorded", "rejected", "recorded"]
    assert rows[1]["code"] == "invalid_ocr_evidence"
    incorrect, accurate = rows[0]["observation_id"], rows[2]["observation_id"]
    detail = api.request(f"{LABELS}/{incorrect}", role="reviewer")
    assert detail["ocr_candidates"][0]["image_id"] == image
    assert detail["ocr_candidates"][0]["raw_text"] == "18 g"
    assert detail["decision"] is None
    api.request(f"{LABELS}/{incorrect}/ocr/0/crop", expected=401)
    api.request(f"{LABELS}/{other}/ocr/0/crop", role="reviewer", expected=404)
    assert api.request(f"{LABELS}/{incorrect}/ocr/0/crop", role="reviewer").startswith(b"\x89PNG")
    api.request(f"{PRODUCTS}/by-gtin/{base['gtin']}", expected=404)
    api.decide(incorrect, "reject", "OCR transcribed 18 instead of 28")
    api.decide(accurate, "accept", "Verified 28 grams against the crop")
    edited = ocr_proposal(base, [{"candidate": candidate}],
                          {field: {"value": "28 g", "reason": "Human checked the printed value"}})
    revised = record(4, edited)[0]["observation_id"]
    detail = api.request(f"{LABELS}/{revised}", role="reviewer")
    assert detail["ocr_candidates"][0]["edit_note"] == "Human checked the printed value"
    assert detail["ocr_candidates"][0]["raw_text"] == "18 g"
    assert detail["decision"] is None
    assert next(claim for claim in detail["claims"] if claim["field"] == field)["normalized"]["value"] == "28"
    api.decide(revised, "accept", "Verified the human transcription edit")
    assert api.request(f"{LABELS}/{revised}", role="reviewer")["decision"]["reviewer"] == "fixture-reviewer"


def exercise(api, db_url, evidence_dir):
    run = {"run_id": RUN_ID, "source": "synthetic-m1", "source_name": "Synthetic M1 labels"}
    body = {"batch_id": BATCH_ID, "proposals": proposals()}
    batches = f"{IMPORTS}/{RUN_ID}/batches"
    finish = f"{IMPORTS}/{RUN_ID}/finish"

    assert api.request("/readyz") == {"status": "ok"}
    assert api.request(REVIEW, expected=401)["code"] == "unauthorized"
    assert api.request(REVIEW, role="import", expected=401)["code"] == "unauthorized"
    api.request(SESSION, role="import", method="POST", expected=401)
    cookie = api.request(SESSION, role="reviewer", method="POST", expected=204)["Set-Cookie"]
    assert "HttpOnly" in cookie and "SameSite=Strict" in cookie
    session = {"Cookie": cookie.split(";", 1)[0]}
    assert api.request(IMPORTS, role="reviewer", body=run, expected=401)["code"] == "unauthorized"
    assert api.request(IMPORTS, role="import", body=run)["run_id"] == RUN_ID
    receipt = api.request(batches, role="import", body=body)
    rows = receipt["rows"]
    assert [row["status"] for row in rows] == ["recorded"] * 6 + ["quarantined"]
    pending = api.request(REVIEW, role="reviewer")["tasks"]
    assert api.request(REVIEW, headers=session)["tasks"] == pending
    api.request(SESSION, headers=session, method="DELETE", expected=403)
    api.request(SESSION, headers={**session, "x-labeldiff-review": "1"}, method="DELETE", expected=204)
    api.request(REVIEW, headers=session, expected=401)
    page = api.request(f"{REVIEW}?limit=3", role="reviewer")
    rest = api.request(f"{REVIEW}?" + urlencode({"cursor": page["next_cursor"]}), role="reviewer")
    assert page["tasks"] + rest["tasks"] == pending and rest["next_cursor"] is None
    by_id = {task["id"]: task for task in pending}
    assert len(by_id) == 7
    first, large, rejected, inherited, corrected, alternate = [row["observation_id"] for row in rows[:6]]
    conflict = rows[-1]["conflict_id"]
    small_item = by_id[first]["details"]["trade_item_id"]
    large_item = by_id[large]["details"]["trade_item_id"]
    assert small_item != large_item
    conflict_path = f"/admin/v1/identity-conflicts/{conflict}"
    api.request(conflict_path, expected=401)
    detail = api.request(conflict_path, role="reviewer")
    assert detail["open"] and detail["history"] == []
    assert detail["current"]["id"] == small_item and Decimal(detail["current"]["each_amount"]) == 350
    assert (Decimal(detail["proposed"]["each_amount"]), detail["proposed"]["each_unit"]) == (1, "kg")
    assert [item["id"] for item in detail["candidates"] if item["compatible"]] == [large_item]
    assert api.request(f"{conflict_path}?query=absent", role="reviewer")["candidates"] == []
    assert by_id[first]["details"]["evidence"][0]["asset_ref"] == "synthetic/label-01.txt"
    assert api.request(PRODUCTS)["products"] == []
    api.request(f"{PRODUCTS}/{small_item}", expected=404)
    api.request(f"{PRODUCTS}/by-gtin/{SMALL_GTIN}", expected=404)

    api.decide(first, "accept", "Initial synthetic transcription", role="import", expected=401)
    api.request(f"{LABELS}/{first}", expected=401)
    detail = api.request(f"{LABELS}/{first}", role="reviewer")
    protein = next(c for c in detail["claims"] if c["field"].startswith("nutrient:protein:"))
    assert protein["raw"]["value"] == "28.00" and protein["normalized"]["value"] == "28"
    assert protein["normalized"]["basis"]["reference"] == "per_100g"
    assert protein["evidence"][0]["reference"] == "synthetic/label-01.txt"
    api.decide(first, "accept", "Initial synthetic transcription")
    exercise_images(api, large, first, evidence_dir)
    api.decide(rejected, "reject", "Known fixture transcription error")
    assert api.decide(rejected, "accept", "Invalid review change", expected=409)["code"] == "review_state_conflict"
    assert api.decide(inherited, "accept", "Invalid inherited evidence", expected=409)["code"] == "unaccepted_claims"
    flag = api.decide(inherited, "flag_partial", "Missing an independent ingredient claim")
    assert api.decide(inherited, "flag_partial", "Missing an independent ingredient claim") == flag
    detail = api.request(f"{LABELS}/{inherited}", role="reviewer")
    assert detail["decision"] is None and detail["partial_flag"]["reviewer"] == "fixture-reviewer"
    assert next(c for c in detail["claims"] if c["field"] == "ingredients")["observation_id"] == rejected
    older_version = rows[0]["version_id"]
    corrected_version = rows[4]["version_id"]
    alternate_version = rows[5]["version_id"]
    api.request(f"{PRODUCTS}/{small_item}/versions/{rows[2]['version_id']}", expected=404)
    api.request(f"{PRODUCTS}/{small_item}/versions/{corrected_version}", expected=404)
    api.request(f"{LABELS}/{corrected}?compare={large}", role="reviewer", expected=404)
    detail = api.request(f"{LABELS}/{corrected}?compare={first}", role="reviewer")
    assert detail["changed_fields"] == ["Ingredients"]
    ingredients = next(c for c in detail["claims"] if c["field"] == "ingredients")
    assert ingredients["previous"] == ["Roasted peanuts", "Salt"]
    assert ingredients["normalized"] == ["Roasted peanuts", "Sea salt"]
    api.decide(corrected, "correct", "Fix the original transcription", replaces_observation_id=first)
    detail = api.request(f"{LABELS}/{corrected}?compare={first}", role="reviewer")
    assert detail["decision"]["replaces_observation_id"] == first
    api.decide(alternate, "accept", "Explicitly accept a separate label variant")

    small_path = f"{PRODUCTS}/by-gtin/{SMALL_GTIN}"
    assert api.request(small_path, expected=409)["code"] == "gtin_conflict"
    assert api.request(f"{PRODUCTS}/{small_item}")["gtins"] == []
    api.decide(conflict, "reassign", "Wrong destination", expected=409, target_trade_item_id=RUN_ID)
    api.decide(conflict, "reassign", "Resolve the barcode to the compatible larger pack", target_trade_item_id=large_item)
    assert api.request(small_path)["id"] == large_item
    detail = api.request(conflict_path, role="reviewer")
    assert not detail["open"] and detail["can_undo"] and detail["current"]["id"] == large_item
    assert detail["history"][0]["reviewer"] == "fixture-reviewer"
    assert detail["history"][0]["reason"] == "Resolve the barcode to the compatible larger pack"
    assert (detail["history"][0]["from_item"], detail["history"][0]["to_item"]) == (small_item, large_item)
    assert api.request(REVIEW, role="reviewer")["recent_conflicts"][0]["id"] == conflict
    api.decide(conflict, "undo", "Restore the original assignment for another review")
    api.request(small_path, expected=409)
    detail = api.request(conflict_path, role="reviewer")
    assert detail["open"] and [row["action"] for row in detail["history"]] == ["undo", "reassign"]
    retry_body = {"batch_id": RETRY_BATCH_ID, "proposals": [body["proposals"][-1]]}
    retried_conflict = api.request(batches, role="import", body=retry_body)
    assert retried_conflict["rows"][0]["conflict_id"] == conflict
    dismissal = api.decide(conflict, "dismiss", "Keep the verified original mapping")
    assert api.request(small_path)["id"] == small_item
    assert api.request(f"{PRODUCTS}/by-gtin/00000001020304")["id"] == small_item
    assert api.request(f"{PRODUCTS}/by-gtin/{LARGE_GTIN}")["id"] == large_item

    selection = {"item_id": small_item, "version_id": corrected_version, "price_inr": "175"}
    large_selection = {"item_id": large_item, "version_id": rows[1]["version_id"], "price_inr": "500"}
    compared = api.request("/v1/compare", body={"selections": [selection, large_selection]})
    entries = compared["entries"]
    assert [entry["net_quantity"] for entry in entries] == [{"amount": "350", "unit": "g"}, {"amount": "1000", "unit": "g"}]
    assert [entry["protein_g_per_pack"]["amount"] for entry in entries] == ["98", "280"]
    assert [entry["cost_inr_per_protein_g"]["amount"] for entry in entries] == ["1.79", "1.79"]
    assert api.request("/v1/compare", body={"selections": [selection, selection]}, expected=400)["code"] == "invalid_comparison"
    invalid_price = {**large_selection, "price_inr": "1.235"}
    api.request("/v1/compare", body={"selections": [selection, invalid_price]}, expected=400)
    invalid_version = {**large_selection, "version_id": corrected_version}
    api.request("/v1/compare", body={"selections": [selection, invalid_version]}, expected=404)
    with_missing_price = api.request("/v1/compare", body={"selections": [selection, {**large_selection, "price_inr": None}]})
    assert with_missing_price["entries"][1]["cost_inr_per_protein_g"] == {"amount": None, "unknown_reason": "missing_price"}

    diff_path = f"{PRODUCTS}/{small_item}/label-diff?"
    correction = api.request(diff_path + urlencode({"before": older_version, "after": corrected_version}))
    assert correction["relationship"] == "after_corrects_before"
    assert correction["before"]["first_observed_on"] == "2026-12-11"
    assert correction["ingredients"] == {
        "before": ["Roasted peanuts", "Salt"], "after": ["Roasted peanuts", "Sea salt"],
    }
    assert correction["net_quantity"] is None and correction["nutrients"] == []
    assert api.request(diff_path + urlencode({"before": corrected_version, "after": alternate_version}))["relationship"] == "coexisting"
    api.request(diff_path + urlencode({"before": older_version, "after": rows[1]["version_id"]}), expected=404)
    api.request(diff_path + urlencode({"before": older_version, "after": older_version}), expected=400)

    state = catalog_state(api, small_item, older_version, corrected_version, alternate_version)
    totals = api.request(finish, role="import", method="POST")
    assert totals["counts"] == {**receipt["counts"], "quarantined": receipt["counts"]["quarantined"] + 1}
    counts = database_counts(db_url)

    # Replay the same import and review requests against the same database.
    assert api.request(IMPORTS, role="import", body=run)["run_id"] == RUN_ID
    assert api.request(batches, role="import", body=body) == receipt
    assert api.request(batches, role="import", body=retry_body) == retried_conflict
    assert api.request(finish, role="import", method="POST") == totals
    api.decide(first, "accept", "Initial synthetic transcription")
    assert api.decide(conflict, "dismiss", "Keep the verified original mapping") == dismissal
    assert database_counts(db_url) == counts
    assert catalog_state(api, small_item, older_version, corrected_version, alternate_version) == state
    return {"import_counts": receipt["counts"], **state, "database_counts": counts}


def database_counts(db_url):
    tables = (
        "trade_items", "observations", "label_versions", "observation_reviews", "identity_conflicts",
        "identity_reviews", "identifiers", "import_runs", "import_batches",
    )
    counts = [f"'{table}', (SELECT count(*) FROM {table})" for table in tables]
    counts += [
        "'active_identifiers', (SELECT count(*) FROM identifiers WHERE retired_at IS NULL)",
        "'published_items', (SELECT count(*) FROM published_item_search)",
    ]
    query = f"SELECT json_build_object({', '.join(counts)})"
    return json.loads(subprocess.check_output(["psql", "-XAt", "-v", "ON_ERROR_STOP=1", db_url, "-c", query]))


def wait_for_origin(process, log):
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline and process.poll() is None:
        if (match := re.search(r"LabelDiff API listening.*127\.0\.0\.1:(\d+)", log.read_text())):
            return f"http://127.0.0.1:{match[1]}"
        time.sleep(0.05)
    raise RuntimeError(f"API did not start on loopback\n{log.read_text()}")


@contextmanager
def disposable_api(*, rust_log="info"):
    executable = ROOT / "rust" / "target" / "debug" / "labeldiff-api"
    with tempfile.TemporaryDirectory(prefix="labeldiff-m1-") as temporary:
        workspace = Path(temporary)
        data = workspace / "pgdata"
        postgres_log = workspace / "postgres.log"
        api_log = workspace / "api.log"
        subprocess.run(["initdb", "-D", data, "-U", "labeldiff_fixture", "--no-locale", "--encoding=UTF8",
                        "--auth-local=trust", "--auth-host=scram-sha-256"], stdout=subprocess.DEVNULL, check=True)
        subprocess.run(["pg_ctl", "-D", data, "-l", postgres_log, "-o", f"-h '' -k {shlex.quote(str(workspace))}", "-w", "start"],
                       stdout=subprocess.DEVNULL, check=True)
        process = None
        try:
            db_url = "postgresql://labeldiff_fixture@localhost/postgres?" + urlencode({"host": str(workspace)})
            evidence_dir = workspace / "evidence"
            env = dict(os.environ, APP_ENV="test", API_BIND_ADDR="127.0.0.1:0", DATABASE_URL=db_url,
                       INTERNAL_IMPORT_TOKEN=secrets.token_hex(32), REVIEWER_TOKEN=secrets.token_hex(32),
                       REVIEWER_ID="fixture-reviewer", RUST_LOG=rust_log, EVIDENCE_DIR=str(evidence_dir))
            subprocess.run([executable, "migrate"], env=env, check=True, stdout=subprocess.DEVNULL)
            with api_log.open("w") as output:
                process = subprocess.Popen([executable], env=env, stdout=output, stderr=subprocess.STDOUT)
                origin = wait_for_origin(process, api_log)
                api = Api(origin, env["INTERNAL_IMPORT_TOKEN"], env["REVIEWER_TOKEN"])
                yield api, db_url, evidence_dir
        finally:
            if process is not None and process.poll() is None:
                process.terminate()
                process.wait(timeout=10)
            subprocess.run(["pg_ctl", "-D", data, "-m", "fast", "-w", "stop"], stdout=subprocess.DEVNULL, check=True)


def main():
    expected = json.loads((FIXTURES / "m1-expected.json").read_text())
    with disposable_api() as (api, db_url, evidence_dir):
        result = exercise(api, db_url, evidence_dir)
        exercise_ocr(api)
        assert result == expected, json.dumps({"expected": expected, "actual": result}, indent=2)
        print(json.dumps(result, indent=2, sort_keys=True))
        print("M1 golden fixture passed, including replay on the same database.")
        print("OCR fixture passed, including scoped crops, manual review, and audited edits.")


if __name__ == "__main__":
    main()
