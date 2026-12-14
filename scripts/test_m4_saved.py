"""Verify saved PurchaseSpec revisions, owner boundaries and the watchlist."""

import argparse
import json
import os
import subprocess
import uuid
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from urllib.error import HTTPError
from urllib.parse import urlencode
from urllib.request import ProxyHandler, Request, build_opener

from test_m1 import REVIEW, ROOT, disposable_api
from test_m3 import built_web, fixture_gtin
from test_m4_preview import seed
from test_m4_prices import FIXTURES, query, run

SPECS = "/v1/specs"
WATCH = "/v1/watchlist"
SESSION = "/v1/consumer/session"
FORM = {"X-LabelDiff-Consumer": "1"}


def register(api):
    value, headers = api.request("/v1/consumer/accounts", method="POST", headers=FORM, expected=201, return_headers=True)
    return value["account_key"], {**FORM, "Cookie": headers["Set-Cookie"].split(";", 1)[0]}


def matched(page, item):
    return next(result for result in page["results"] if result["item_id"] == item)


def exercise_saved(api, database, fixture):
    items, exact_price, _, version_id = fixture
    item = items["Exact budget"]
    stale_item = items["Stale offer"]
    key, owner = register(api)
    _, outsider = register(api)
    specification = json.loads((FIXTURES / "purchase-spec-v1.json").read_text())
    specification["name"] = "Private budget draft"
    specification["price_context"]["location_scope"] = {"scope": "national"}
    submission = {"submission_key": str(uuid.uuid4()), "spec": specification}

    api.request(SPECS, expected=401)
    api.request(SPECS, role="reviewer", expected=401)
    api.request(REVIEW, headers=owner, expected=401)
    api.request(WATCH, expected=401)
    api.request(SPECS, body=submission, headers={"Cookie": owner["Cookie"]}, expected=403)
    api.request(SPECS, body={**submission, "spec": {**specification, "requirements": []}}, headers=owner, expected=400)
    saved, headers = api.request(SPECS, body=submission, headers=owner, expected=201, return_headers=True)
    assert headers["Cache-Control"] == "private, no-store"
    path = SPECS + "/" + saved["id"]
    run_path = path + "/matches"
    assert saved["revision"] == 1 and not saved["replayed"]
    assert api.request(SPECS, body=submission, headers=owner) == {**saved, "replayed": True}
    api.request(SPECS, body={**submission, "spec": {**specification, "name": "A different name"}}, headers=owner, expected=409)
    assert [row["id"] for row in api.request(SPECS, headers=owner)["specs"]] == [saved["id"]]
    assert api.request(SPECS, headers=outsider)["specs"] == []
    api.request(path, headers=outsider, expected=404)
    api.request(run_path, headers=outsider, expected=404)
    api.request(
        path, method="PATCH", headers=outsider, expected=404,
        body={**submission, "base_version_id": saved["version_id"]},
    )
    api.request(
        run_path, method="POST", headers=outsider, expected=404,
        body={"version_id": saved["version_id"], "submission_key": str(uuid.uuid4())},
    )
    api.request(path, method="DELETE", headers=outsider, expected=404)
    private = api.request(path, headers=owner)
    assert private["spec"] == specification and private["current_version_id"] == saved["version_id"]
    frozen = api.request(run_path, headers=owner)
    assert frozen["evaluation"]["id"] == saved["evaluation_id"]
    assert frozen["version_id"] == saved["version_id"]
    exact = matched(frozen, item)["candidate"]
    assert exact["evaluation"]["state"] == "match"
    assert exact["evaluation"]["versions"][0]["version_id"] == version_id
    assert exact["evaluation"]["versions"][0]["rules"][4]["price"]["observation_id"] == exact_price
    assert matched(frozen, stale_item)["price_stale"] is True
    assert matched(frozen, item)["price_stale"] is False

    watch_path = WATCH + "/" + item
    api.request(watch_path, method="PUT", headers={"Cookie": owner["Cookie"]}, expected=403)
    for _ in range(2):
        api.request(watch_path, method="PUT", headers=owner, expected=204)
    api.request(WATCH + "/" + str(uuid.uuid4()), method="PUT", headers=owner, expected=404)
    watched = api.request(WATCH, headers=owner)["items"]
    assert [row["item_id"] for row in watched] == [item]
    assert watched[0]["saved_result"]["spec_id"] == saved["id"]
    assert watched[0]["saved_result"]["evaluation_id"] == saved["evaluation_id"]
    assert api.request(WATCH, headers=outsider)["items"] == []
    api.request(watch_path, method="DELETE", headers=outsider, expected=204)
    assert len(api.request(WATCH, headers=owner)["items"]) == 1
    api.request(watch_path, method="PUT", headers=outsider, expected=204)
    assert api.request(WATCH, headers=outsider)["items"][0]["saved_result"] is None
    api.request(watch_path, method="DELETE", headers=owner, expected=204)
    assert api.request(WATCH, headers=owner)["items"] == []
    assert len(api.request(WATCH, headers=outsider)["items"]) == 1
    api.request(watch_path, method="PUT", headers=owner, expected=204)

    changed_price = json.loads((FIXTURES / "price-observation.json").read_text())
    changed = run("record-price", {
        **changed_price, "listing_key": "price-0", "gtin": fixture_gtin(100),
        "record_key": "newer-saved-price", "location": {"scope": "national"},
        "observed_at": datetime.now(timezone.utc).isoformat(), "amount_paise": 20000,
    }, database)
    assert changed.returncode == 0, changed.stderr
    assert api.request(run_path, headers=owner) == frozen
    again = {"version_id": saved["version_id"], "submission_key": str(uuid.uuid4())}
    revised_run = api.request(run_path, body=again, headers=owner)
    assert api.request(run_path, body=again, headers=owner) == revised_run
    current = api.request(run_path, headers=owner)
    assert current["evaluation"]["id"] == revised_run["id"]
    later = matched(current, item)["candidate"]
    assert later["evaluation"]["state"] == "mismatch"
    assert later["evaluation"]["versions"][0]["rules"][4]["price"]["observation_id"] == json.loads(changed.stdout)["id"]
    historical = api.request(run_path + "?" + urlencode({"evaluation": saved["evaluation_id"]}), headers=owner)
    assert matched(historical, item) == matched(frozen, item)

    # Two edits of the same base race. Exactly one revision commits.
    def update(suffix):
        body = {
            "submission_key": str(uuid.uuid4()), "base_version_id": saved["version_id"],
            "spec": {**specification, "name": f"Revised {suffix}"},
        }
        try:
            return body, api.request(path, method="PATCH", body=body, headers=owner)
        except AssertionError as error:
            details = error.args[0]
            assert details[2] == 409 and details[3]["code"] == "stale_revision", details
            return body, None

    with ThreadPoolExecutor(max_workers=2) as workers:
        edits = list(workers.map(update, ("one", "two")))
    assert sum(receipt is not None for _, receipt in edits) == 1
    body, revised = next((body, receipt) for body, receipt in edits if receipt)
    assert revised["revision"] == 2 and revised["version_id"] != saved["version_id"]
    assert api.request(path, method="PATCH", body=body, headers=owner) == {**revised, "replayed": True}
    newest = api.request(path, headers=owner)
    assert [entry["revision"] for entry in newest["revisions"]] == [2, 1]
    old = api.request(path + "?" + urlencode({"version": saved["version_id"]}), headers=owner)
    assert old["spec"] == specification and old["current_version_id"] == revised["version_id"]
    assert api.request(WATCH, headers=owner)["items"][0]["saved_result"]["version_id"] == revised["version_id"]
    api.request(run_path + "?" + urlencode({"evaluation": saved["evaluation_id"]}), headers=owner, expected=404)
    api.request(run_path, body={**again, "submission_key": str(uuid.uuid4())}, headers=owner, expected=409)

    # The saved report is historical and cannot renew a stale observation.
    refreshed = api.request(run_path, headers=owner)
    assert matched(refreshed, stale_item)["price_stale"] is True
    api.request(SESSION, method="DELETE", headers=owner, expected=204)
    api.request(SPECS, headers=owner, expected=401)
    api.request(WATCH, headers=owner, expected=401)
    renewed = api.request(SESSION, body={"account_key": key}, headers=FORM, expected=204)
    resumed = {**FORM, "Cookie": renewed["Set-Cookie"].split(";", 1)[0]}
    api.request(path, method="DELETE", headers={"Cookie": resumed["Cookie"]}, expected=403)
    for _ in range(2):
        api.request(path, method="DELETE", headers=resumed, expected=204)
    api.request(path, headers=resumed, expected=404)
    api.request(run_path, headers=resumed, expected=404)
    api.request(path, method="PATCH", headers=resumed, body=body, expected=404)
    assert api.request(SPECS, headers=resumed)["specs"] == []
    assert api.request(WATCH, headers=resumed)["items"][0]["saved_result"] is None
    archived = query(database, f"""
        SELECT json_build_object('deleted', deleted_at IS NOT NULL, 'monitoring_enabled', monitoring_enabled,
            'revisions', (SELECT count(*) FROM purchase_spec_versions v WHERE v.spec_id = s.id))
        FROM purchase_specs s WHERE s.id = '{saved["id"]}';
    """)
    assert archived == {"deleted": True, "monitoring_enabled": False, "revisions": 2}


def exercise_web(origin):
    opener = build_opener(ProxyHandler({}))
    response = opener.open(origin + "/watchlist", timeout=8)
    with response:
        assert "/contributions/sign-in" in response.geturl()
        assert "Sign in to your account" in response.read().decode()
    forged = Request(origin + "/specs", data=urlencode({"intent": "save"}).encode(), headers={
        "Accept": "text/html", "Origin": "https://other.example", "Content-Type": "application/x-www-form-urlencoded",
    })
    try:
        opener.open(forged, timeout=8)
    except HTTPError as error:
        assert error.status == 403
    else:
        raise AssertionError("cross-site form was accepted")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--playwright", action="store_true")
    args = parser.parse_args()
    with disposable_api() as (api, database, _):
        fixtures = seed(api, database)
        if not args.playwright:
            exercise_saved(api, database, fixtures)
        with built_web(api) as (origin, temporary):
            exercise_web(origin)
            if args.playwright:
                command = ["pnpm", "--dir", "web", "exec", "playwright", "test", "src/e2e/saved-specs.spec.ts",
                           "--workers=1", f"--output={temporary}/playwright-results"]
                subprocess.run(command, cwd=ROOT, env=dict(
                    os.environ, LABELDIFF_SAVED_ORIGIN=origin, LABELDIFF_WATCH_ITEM=fixtures[0]["Exact budget"]),
                    check=True)
    print("Saved PurchaseSpec passed for owner boundaries, immutable evaluations, revisions, and watchlist state.")


if __name__ == "__main__":
    main()
