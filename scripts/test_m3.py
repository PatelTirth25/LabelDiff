"""Check catalog SSR against the built web app and disposable PostgreSQL."""

import os
import socket
import subprocess
import tempfile
import time
import uuid
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode
from urllib.request import ProxyHandler, Request, build_opener

from test_m1 import IMPORTS, LABELS, PRODUCTS, ROOT, disposable_api, fixture_png, proposals


def fixture_gtin(index):
    body = f"999000{index:05d}"
    check = -sum(int(digit) * (3 if slot % 2 == 0 else 1)
                 for slot, digit in enumerate(reversed(body))) % 10
    return body + str(check)


def seed(api):
    run = str(uuid.uuid4())
    api.request(IMPORTS, role="import", body={
        "run_id": run, "source": "synthetic-catalog", "source_name": "Synthetic catalog labels",
    })
    base = proposals()[0]
    rows = [
        {**base, "source_key": f"fixture-{index}", "gtin": fixture_gtin(index),
         "quantity_raw": f"{250 + index * 10} g"}
        for index in range(13)
    ]
    rows += [
        {**base, "source_key": "fixture-source-only", "gtin": fixture_gtin(13),
         "family": "Protein Bar", "variant": "Chocolate", "category": "protein_bars",
         "source_kind": "source_assertion", "ingredients": None, "nutrients": None, "observed_on": None},
        {**base, "source_key": "fixture-private", "gtin": fixture_gtin(14),
         "family": "Unpublished fixture", "ingredients": ["Private fixture claim"]},
    ]
    added = api.request(f"{IMPORTS}/{run}/batches", role="import", body={
        "batch_id": str(uuid.uuid4()), "proposals": rows,
    })["rows"]
    assert all(row["status"] == "recorded" for row in added)
    for row in added[:-1]:
        api.decide(row["observation_id"], "accept", "Synthetic catalog evidence verified")

    observation = added[0]["observation_id"]
    upload = f"{LABELS}/{observation}/images/panels"
    public, private = [
        api.request(f"{upload}/{panel}", role="reviewer", method="PUT",
                    headers={"Content-Type": "image/png"}, body=fixture_png())["id"]
        for panel in ("nutrition", "front")
    ]
    api.request(f"{LABELS}/{observation}/images/{public}/publication", role="reviewer", method="PUT",
                body={"approved": True, "reason": "Synthetic preview approved"}, expected=204)
    original = rows[1]
    protein = original["nutrients"][0]
    variants = api.request(f"{IMPORTS}/{run}/batches", role="import", body={
        "batch_id": str(uuid.uuid4()),
        "proposals": [
            {**original, "source_revision": "earlier-seeing", "observed_on": "2026-12-10"},
            {**original, "source_revision": "reviewed-correction", "ingredients": ["Roasted peanuts", "Sea salt"],
             "nutrients": [{**protein, "value": "27"}], "observed_on": "2026-12-12"},
            {**original, "source_revision": "coexisting-label", "ingredients": ["Roasted peanuts", "Salt", "Sugar"],
             "nutrients": [{**protein, "value": "26"}], "observed_on": None,
             "observed_at": "2026-12-11T20:30:00Z"},
        ],
    })["rows"]
    api.decide(variants[0]["observation_id"], "accept", "An earlier dated observation of the same label")
    api.decide(variants[1]["observation_id"], "correct", "Correct the recorded label transcription",
               replaces_observation_id=added[1]["observation_id"])
    api.decide(variants[2]["observation_id"], "accept", "Another reviewed label on this pack")
    items = api.request(PRODUCTS)["products"]
    label = next(item for item in items if item["each_amount"] == "250" and item["family"] == "Peanut Butter")
    imported = next(item for item in items if item["family"] == "Protein Bar")
    assert label["reviewed_label"] and not imported["reviewed_label"]
    historical = next(item for item in items if item["each_amount"] == "260" and item["family"] == "Peanut Butter")
    return label["id"], imported["id"], public, private, {
        "item": historical["id"], "original": added[1]["version_id"], "corrected": variants[1]["version_id"],
        "alternate": variants[2]["version_id"], "label_version": added[0]["version_id"], "imported_version": added[13]["version_id"],
    }


def exercise_web(api, origin, records):
    label, imported, public, private, versions = records
    opener = build_opener(ProxyHandler({}))

    def request(path, expected=200):
        try:
            response = opener.open(Request(origin + path, headers={"Accept": "text/html"}), timeout=10)
        except HTTPError as error:
            response = error
        with response:
            body = response.read()
            assert response.status == expected, (path, response.status, expected)
            return body.decode() if response.headers.get_content_type() == "text/html" else body

    home = request("/")
    assert "Know what" in home and "/catalog/hero.webp" in home
    assert api.origin not in home and "Unpublished fixture" not in home
    assert "Peanut butter" in request("/category/peanut-butter")
    assert "Protein Bar" in request("/category/protein-bars")
    request("/category/unknown", 404)
    request("/search?category=invalid", 400)
    assert "No matching products" in request("/search?q=unrelated+keyword")

    query = {"q": "groundnut butter", "category": "peanut_butter"}
    first = request("/search?" + urlencode(query))
    assert "12 products on this page" in first and "Reviewed label" in first
    typo = request("/search?q=peenut+butter&category=peanut_butter")
    assert "12 products on this page" in typo
    first_api = api.request(f"{PRODUCTS}?query=groundnut+butter&category=peanut_butter&limit=12")
    assert first_api["next_cursor"] in first
    second = request("/search?" + urlencode({**query, "cursor": first_api["next_cursor"]}))
    assert "1 product on this page" in second and "First page" in second

    page = request(f"/products/{label}")
    for text in ("Roasted peanuts", "28 g", "Reviewed label transcription", "11 Dec 2026",
                 "Net quantity", "250 g", f"{origin}/products/{label}", f"/v1/evidence/{public}/preview"):
        assert text in page, text
    assert private not in page and api.origin not in page and "synthetic/label-01" not in page
    assert request(f"/v1/evidence/{public}/preview").startswith(b"\xff\xd8")
    request(f"/v1/evidence/{private}/preview", 404)
    other = request(f"/products/{imported}")
    assert "Imported source record" in other and "Observed Unknown" in other and "Unknown · no nutrition" in other
    request(f"/products/{uuid.uuid4()}", 404)
    request(f"/products/{label}?version={uuid.uuid4()}", 404)

    assert "Compare this label" in page and "Label history" in page
    item_key = f"{label}.{versions['label_version']}"
    imported_key = f"{imported}.{versions['imported_version']}"
    one = request("/compare?" + urlencode({"items": item_key, "choose": imported}))
    assert "Selected labels" in one and imported_key in one and "Add label" in one
    selections = [("items", item_key), ("items", imported_key), ("price", "140"), ("price", "")]
    compare = request("/compare?" + urlencode(selections))
    for text in ("Label comparison", "70 g", "₹2", "Pack price missing", "Imported source record", "Unknown"):
        assert text in compare, text
    assert item_key in compare and imported_key in compare and api.origin not in compare
    added = request("/compare?" + urlencode({"items": item_key, "add": imported_key, "price": "140"}))
    assert "Label comparison" in added and "70 g" in added and "₹2" in added
    removed = request("/compare?" + urlencode([*selections, ("remove", imported_key)]))
    assert "Selected labels" in removed and "Label comparison" not in removed
    request("/compare?" + urlencode([("items", item_key), ("items", item_key)]), 400)

    history = f"/products/{versions['item']}/history?"
    correction = request(history + urlencode({"before": versions["original"], "after": versions["corrected"]}))
    for text in ("Label history", "First observed 10 Dec 2026", "First observed 12 Dec 2026",
                 "corrects the transcription", "Sea salt", "28 g", "27 g", "Earlier labels and transition dates may be unknown"):
        assert text in correction, text
    coexisting = request(history + urlencode({"before": versions["corrected"], "after": versions["alternate"]}))
    assert "Both labels are active" in coexisting and "Sugar" in coexisting
    request(history + urlencode({"before": versions["original"], "after": versions["imported_version"]}), 404)

    client_files = (ROOT / "web" / "build" / "client").rglob("*.js")
    for file in client_files:
        bundle = file.read_bytes()
        for private_value in (b"API_INTERNAL_ORIGIN", api.origin.encode(), b"INTERNAL_IMPORT_TOKEN", b"REVIEWER_TOKEN"):
            assert private_value not in bundle, file.name


def main():
    with disposable_api() as (api, _, _), tempfile.TemporaryDirectory(prefix="labeldiff-m3-") as temporary:
        records = seed(api)
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            port = listener.getsockname()[1]
        web_origin = f"http://127.0.0.1:{port}"
        web_log = Path(temporary) / "web.log"
        env = dict(os.environ, HOST="127.0.0.1", PORT=str(port), ORIGIN=web_origin, API_INTERNAL_ORIGIN=api.origin)
        with web_log.open("w") as log:
            process = subprocess.Popen(["node", ROOT / "web" / "build"], env=env, stdout=log, stderr=subprocess.STDOUT)
            try:
                opener = build_opener(ProxyHandler({}))
                for _ in range(100):
                    try:
                        with opener.open(web_origin + "/status", timeout=3):
                            break
                    except URLError:
                        if process.poll() is not None:
                            raise RuntimeError(web_log.read_text()) from None
                        time.sleep(.05)
                else:
                    raise RuntimeError(web_log.read_text())
                exercise_web(api, web_origin, records)
            finally:
                process.terminate()
                process.wait(timeout=10)
    print("Catalog SSR passed for search, comparison, label history, unknown fields, and public evidence boundaries.")


if __name__ == "__main__":
    main()
