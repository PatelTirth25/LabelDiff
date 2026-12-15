"""Measure the local deterministic catalog, receipt refresh, and storage path."""

import json
import os
import sys
from datetime import datetime, timezone
from pathlib import Path
from statistics import median
from tempfile import TemporaryDirectory
from time import perf_counter
from unittest.mock import patch

from test_m1 import ROOT, disposable_api
from test_m4_prices import BINARY, FIXTURES, query
from test_m5_worker import drain
from test_operations import pg_env, run, seed


def ms(start):
    return round((perf_counter() - start) * 1000, 2)


def sample_ms(action, count=20):
    action()  # Warm the request path and database caches before recording.
    times = []
    for _ in range(count):
        start = perf_counter()
        action()
        times.append(ms(start))
    return {"requests": count, "median": round(median(times), 2), "min": min(times), "max": max(times)}


def refresh(api, database, owner):
    receipt = json.loads((FIXTURES / "price-observation.json").read_text())
    receipt.update(
        source_kind="authorized_receipt",
        source_key="m6-cost-fixture",
        record_key="m6-cost-observation",
        observed_at=datetime.now(timezone.utc).isoformat(),
    )
    cmd = [BINARY, "import-receipts", "m6-cost-synthetic-permission"]
    env = dict(os.environ, DATABASE_URL=database, APP_ENV="test")
    payload = json.dumps(receipt) + "\n"
    assert api.request("/v1/notifications", headers=owner)["items"] == []
    start = perf_counter()
    imported = run(cmd, input=payload, text=True, env=env, timeout=10)
    import_ms = ms(start)
    assert json.loads(imported)["recorded"] == 1
    drain(database)
    notifications = api.request("/v1/notifications", headers=owner)["items"]
    refresh_ms = ms(start)
    assert len(notifications) == 1 and notifications[0]["kind"] == "match_gained"
    start = perf_counter()
    replayed = run(cmd, input=payload, text=True, env=env, timeout=10)
    replay_ms = ms(start)
    assert json.loads(replayed)["replayed"] == 1
    drain(database)
    assert api.request("/v1/notifications", headers=owner)["items"] == notifications
    return {
        "observations": 1,
        "import_ms": import_ms,
        "import_to_inbox_ms": refresh_ms,
        "replay_ms": replay_ms,
        "notifications_after_replay": len(notifications),
    }


def storage(database, evidence, work):
    identity = work / "age-identity"
    run(["age-keygen", "-o", identity], timeout=10)
    recipient = run(["age-keygen", "-y", identity], text=True, timeout=10).strip()
    archive = work / "cost-probe.age"
    start = perf_counter()
    command = [sys.executable, ROOT / "scripts" / "backup.py", "create",
               "--archive", archive, "--evidence", evidence, "--scratch", work, "--recipient", recipient]
    manifest = run(command, text=True, env=pg_env(database), timeout=25)
    backup_ms = ms(start)
    files = [path for path in evidence.iterdir() if path.suffix in {".png", ".jpg"}]
    assert json.loads(manifest)["evidence_objects"] == len(files)
    return {
        "evidence_objects": len(files),
        "evidence_bytes": sum(path.stat().st_size for path in files),
        "encrypted_backup_bytes": archive.stat().st_size,
        "backup_ms": backup_ms,
    }


def main():
    disabled = {"APP_ENV": "test", "NOTIFICATION_MODE": "off", "OPENAI_API_KEY": "", "RESEND_API_KEY": ""}
    with patch.dict(os.environ, disabled), disposable_api() as (api, database, evidence):
        credential, _, _, _ = seed(api)
        headers = {"X-LabelDiff-Consumer": "1"}
        session = api.request("/v1/consumer/session", headers=headers, body={"account_key": credential}, expected=204)
        owner = {**headers, "Cookie": session["Set-Cookie"].split(";", 1)[0]}
        drain(database)
        spec = json.loads((FIXTURES / "purchase-spec-v1.json").read_text())
        with TemporaryDirectory(prefix="labeldiff-m6-cost-") as temp:
            result = {
                "data": "synthetic_disposable",
                "published_items": query(database, "SELECT count(*) FROM catalog_products;"),
                "provider_requests": 0,
                "provider_charge_inr": 0,
                "catalog_lookup_ms": sample_ms(lambda: api.request("/v1/products/by-gtin/01020304")),
                "spec_preview_ms": sample_ms(lambda: api.request("/v1/specs/preview", body={"spec": spec})),
                "refresh": refresh(api, database, owner),
                "storage": storage(database, evidence, Path(temp)),
            }
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
