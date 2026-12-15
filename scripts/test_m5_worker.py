"""Verify event delivery, worker failure recovery and spec targeting in PostgreSQL."""

import json
import os
import select
import subprocess
import uuid
from contextlib import contextmanager
from datetime import datetime, timezone
from time import monotonic, sleep

from test_m1 import IMPORTS, REVIEW, disposable_api, proposals
from test_m3 import fixture_gtin
from test_m4_prices import BINARY, FIXTURES, query, run
from test_m4_saved import SPECS, WATCH, register


def key():
    return str(uuid.uuid4())


def eventually(check, timeout=12):
    deadline = monotonic() + timeout
    while True:
        result = check()
        if result:
            return result
        assert monotonic() < deadline, "timed out waiting for the worker"
        sleep(0.05)


@contextmanager
def worker(database, *, once=False):
    args = [BINARY, "worker", *(["--once"] if once else [])]
    with subprocess.Popen(args, env=dict(os.environ, DATABASE_URL=database), stdout=subprocess.DEVNULL) as process:
        try:
            yield process
        finally:
            if process.poll() is None:
                process.terminate()
            process.wait(timeout=12)


def once(database):
    with worker(database, once=True) as process:
        assert process.wait(timeout=12) == 0


def drain(database):
    with worker(database):
        eventually(lambda: query(database, """
            SELECT to_json(NOT EXISTS (SELECT FROM catalog_outbox WHERE dispatched_at IS NULL)
               AND NOT EXISTS (SELECT FROM reevaluation_jobs WHERE status IN ('queued', 'running')));
        """))
    assert query(database, "SELECT count(*) FROM reevaluation_jobs WHERE status = 'dead';") == 0


def targets(database, source):
    return query(database, f"""
        SELECT coalesce(json_agg(json_build_array(j.spec_version_id, j.item_id) ORDER BY j.spec_version_id), '[]')
        FROM reevaluation_jobs j JOIN catalog_outbox e ON e.id = j.event_id
        WHERE e.source_id = '{source}' AND j.spec_version_id IS NOT NULL;
    """)


def runs(database, job):
    return query(database, f"""
        SELECT count(*) FROM match_evaluations WHERE submission_key = '{job}' AND kind = 'incremental';
    """)


def running(database, count):
    jobs = query(database, """
        SELECT coalesce(json_agg(json_build_array(id, lease_token)), '[]')
        FROM reevaluation_jobs WHERE status = 'running' AND spec_version_id IS NOT NULL;
    """)
    return jobs if len(jobs) == count else None


@contextmanager
def lock_spec(database, spec_id):
    # Keep a real write lock open so the worker reaches the final revision check
    # before the test releases the lock or commits a new revision.
    with subprocess.Popen(["psql", "-XqAt", "-v", "ON_ERROR_STOP=1", database],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as process:
        try:
            process.stdin.write(f"BEGIN; SELECT id FROM purchase_specs WHERE id = '{spec_id}' FOR NO KEY UPDATE;\n")
            process.stdin.flush()
            assert select.select([process.stdout], [], [], 5)[0]
            assert process.stdout.readline().strip() == spec_id
            yield process.stdin
        finally:
            if process.poll() is None:
                process.stdin.close()
                process.wait(timeout=5)
            assert process.returncode == 0


def exercise_catalog(api, database):
    _, owner = register(api)
    spec = json.loads((FIXTURES / "purchase-spec-v1.json").read_text())
    spec["price_context"]["location_scope"] = {"scope": "national"}
    label_spec = {**spec, "requirements": [spec["requirements"][1]], "price_context": None}

    def save(specification):
        submission = {"submission_key": key(), "spec": specification}
        saved = api.request(SPECS, body=submission, headers=owner, expected=201)
        assert api.request(SPECS, body=submission, headers=owner) == {**saved, "replayed": True}
        return saved

    budget = save(spec)
    label = save(label_spec)
    city = save({**spec, "price_context": {**spec["price_context"], "location_scope": {
        "scope": "city", "state": "KA", "city": "Bengaluru",
    }}})
    bars = save({**label_spec, "category": "protein_bars"})
    paused = save(label_spec)
    retired = save(label_spec)
    api.request(f"{SPECS}/{retired['id']}", method="DELETE", headers=owner, expected=204)
    assert query(database, f"""
        UPDATE purchase_specs SET monitoring_enabled = false WHERE id = '{paused["id"]}';
        SELECT count(*) FROM catalog_outbox WHERE event_type = 'spec_revised';
    """) == 6
    drain(database)

    run_id = key()
    api.request(IMPORTS, role="import", body={"run_id": run_id, "source": "synthetic-worker",
                                            "source_name": "Synthetic worker fixture"})
    gtin = fixture_gtin(200)
    original = {**proposals()[0], "gtin": gtin, "source_key": "worker-label", "source_kind": "label_transcription"}

    def record_label(row):
        response = api.request(f"{IMPORTS}/{run_id}/batches", role="import",
                               body={"batch_id": key(), "proposals": [row]})["rows"][0]
        assert response["status"] == "recorded"
        return response["observation_id"]

    observation = record_label(original)
    item = next(task["details"]["trade_item_id"] for task in api.request(REVIEW, role="reviewer")["tasks"]
                if task["id"] == observation)
    rolled_back_id = key()
    assert query(database, f"""
        BEGIN;
        INSERT INTO observation_reviews (id, observation_id, trade_item_id, action, reviewer, reason)
        VALUES ('{rolled_back_id}', '{observation}', '{item}', 'accept', 'fixture', 'Check rollback');
        SELECT count(*) FROM catalog_outbox WHERE source_id = '{rolled_back_id}';
        ROLLBACK;
    """) == 1
    assert query(database, f"""
        SELECT (SELECT count(*) FROM observation_reviews WHERE id = '{rolled_back_id}')
             + (SELECT count(*) FROM catalog_outbox WHERE source_id = '{rolled_back_id}');
    """) == 0

    def check_review(observation_id, expected_type, expected_state):
        event = query(database, f"""
            SELECT json_build_array(e.id, e.event_type, r.id)
            FROM observation_reviews r JOIN catalog_outbox e ON e.source_id = r.id
            WHERE r.observation_id = '{observation_id}';
        """)
        assert event[1] == expected_type
        assert query(database, f"SELECT to_json(dispatched_at IS NULL) FROM catalog_outbox WHERE id = {event[0]};")
        drain(database)
        assert targets(database, event[2]) == sorted([[row["version_id"], item] for row in (budget, label, city)])
        assert query(database, f"""
            SELECT to_json(m.state) FROM reevaluation_jobs j
            JOIN match_evaluations e ON e.submission_key = j.id AND e.kind = 'incremental'
            JOIN match_results m ON m.evaluation_id = e.id
            WHERE j.event_id = {event[0]} AND j.spec_version_id = '{budget["version_id"]}';
        """) == expected_state
        return event[0]

    accepted = api.decide(observation, "accept", "Reviewed worker fixture")
    assert api.decide(observation, "accept", "Reviewed worker fixture") == accepted
    event_id = check_review(observation, "version_accepted", "unknown")
    corrected = record_label({**original, "source_revision": "corrected", "ingredients": ["Roasted peanuts", "Sugar"]})
    api.decide(corrected, "correct", "Correct synthetic ingredients", replaces_observation_id=observation)
    check_review(corrected, "publication_corrected", "mismatch")
    assert query(database, f"""
        SELECT count(*) FROM match_evaluations WHERE kind = 'incremental' AND spec_version_id = '{bars["version_id"]}';
    """) == 0

    # Replay the same durable outbox event through the dispatch path.
    assert query(database, f"""
        UPDATE catalog_outbox SET dispatched_at = NULL WHERE id = {event_id};
        SELECT count(*) FROM reevaluation_jobs WHERE event_id = {event_id};
    """) == 4
    drain(database)
    assert query(database, f"SELECT count(*) FROM reevaluation_jobs WHERE event_id = {event_id};") == 4

    path = f"{SPECS}/{budget['id']}/matches"
    assert api.request(path, headers=owner)["evaluation"]["id"] == budget["evaluation_id"]
    api.request(f"{WATCH}/{item}", method="PUT", headers=owner, expected=204)
    latest = api.request(WATCH, headers=owner)["items"][0]["saved_result"]
    assert latest["evaluation_id"] != budget["evaluation_id"] and latest["candidate"]["product"]["id"] == item
    selected = api.request(f"{SPECS}/{latest['spec_id']}/matches?evaluation={latest['evaluation_id']}", headers=owner)
    assert selected["evaluation"]["id"] == latest["evaluation_id"]
    assert [result["item_id"] for result in selected["results"]] == [item]

    return budget, owner, item, gtin


def exercise_worker(api, database, budget, owner, item, gtin):
    template = json.loads((FIXTURES / "price-observation.json").read_text())

    def price(record_key, **overrides):
        payload = {**template, "gtin": gtin, "location": {"scope": "national"}, "record_key": record_key,
                   "observed_at": datetime.now(timezone.utc).isoformat(), **overrides}
        recorded = run("record-price", payload, database)
        assert recorded.returncode == 0, recorded.stderr
        replayed = run("record-price", payload, database)
        assert replayed.returncode == 0, replayed.stderr
        assert json.loads(recorded.stdout)["id"] == json.loads(replayed.stdout)["id"]
        return json.loads(recorded.stdout)["id"]

    mapped = price("worker-mapped")
    unmapped = price("worker-unmapped", gtin=None)
    with lock_spec(database, budget["id"]) as lock:
        with worker(database) as first:
            old = eventually(lambda: running(database, 1))[0]
            with worker(database, once=True) as second:
                leases = eventually(lambda: running(database, 2))
                assert old in leases and len({job for job, _ in leases}) == 2
                first.kill()
                assert first.wait(timeout=5) < 0 and second.poll() is None
                assert runs(database, old[0]) == 0
                # Release the spec lock while the live worker is still running.
                lock.write("COMMIT;\n")
                lock.flush()
                assert second.wait(timeout=5) == 0
    once(database)
    assert running(database, 1) == [old]
    assert runs(database, old[0]) == 0
    # Advance the dead worker's lease deadline in the disposable fixture.
    assert query(database, f"""
        UPDATE reevaluation_jobs SET lease_until = clock_timestamp() WHERE id = '{old[0]}' AND lease_token = '{old[1]}';
        SELECT attempts FROM reevaluation_jobs WHERE id = '{old[0]}';
    """) == 1
    drain(database)
    assert query(database, f"SELECT attempts FROM reevaluation_jobs WHERE id = '{old[0]}';") == 2
    assert runs(database, old[0]) == 1
    for price_id in (mapped, unmapped):
        assert targets(database, price_id) == [[budget["version_id"], item]]

    changed = price("worker-revision-race")
    once(database)  # Dispatch the price event and leave its item job queued.
    version = key()
    with lock_spec(database, budget["id"]) as lock:
        with worker(database, once=True) as process:
            eventually(lambda: query(database, """
                SELECT to_json(EXISTS (
                    SELECT FROM pg_stat_activity WHERE wait_event_type = 'Lock'
                      AND query LIKE 'SELECT s.id FROM purchase_specs s JOIN purchase_spec_versions%'
                ));
            """))
            stale_job = running(database, 1)[0][0]
            lock.write(f"""
                INSERT INTO purchase_spec_versions (id, spec_id, revision, base_version_id, submission_key, specification)
                SELECT '{version}', spec_id, revision + 1, id, gen_random_uuid(), specification
                FROM purchase_spec_versions WHERE id = '{budget["version_id"]}';
                COMMIT;
            """)
            lock.flush()
            assert process.wait(timeout=5) == 0
    assert runs(database, stale_job) == 0
    assert targets(database, changed) == [[budget["version_id"], item]]
    drain(database)
    assert targets(database, version) == [[version, item]]
    assert query(database, f"""
        SELECT count(*) FROM match_evaluations WHERE spec_version_id = '{version}' AND kind = 'incremental';
    """) == 1
    assert api.request(f"{SPECS}/{budget['id']}", headers=owner)["current_version_id"] == version

    failure = price("worker-failure")
    once(database)
    failed_job = query(database, f"""
        CREATE FUNCTION fixture_reject_evaluation() RETURNS TRIGGER LANGUAGE plpgsql AS $$
        BEGIN
            RAISE EXCEPTION 'Synthetic evaluation write failure';
        END;
        $$;
        CREATE TRIGGER fixture_reject_evaluation BEFORE INSERT ON match_evaluations
            FOR EACH ROW WHEN (NEW.kind = 'incremental') EXECUTE FUNCTION fixture_reject_evaluation();
        SELECT to_json(j.id) FROM reevaluation_jobs j JOIN catalog_outbox e ON e.id = j.event_id
        WHERE e.source_id = '{failure}' AND j.spec_version_id = '{version}';
    """)
    once(database)
    assert query(database, f"""
        SELECT json_build_array(status, attempts, last_error, available_at > clock_timestamp())
        FROM reevaluation_jobs WHERE id = '{failed_job}';
    """) == ["queued", 1, "save_result", True]
    for attempts in range(2, 6):
        assert query(database, f"""
            UPDATE reevaluation_jobs SET available_at = clock_timestamp() WHERE id = '{failed_job}';
            SELECT attempts FROM reevaluation_jobs WHERE id = '{failed_job}';
        """) == attempts - 1
        once(database)
    assert query(database, f"""
        SELECT json_build_array(status, attempts, last_error)
        FROM reevaluation_jobs WHERE id = '{failed_job}';
    """) == ["dead", 5, "save_result"]
    assert runs(database, failed_job) == 0
    once(database)
    assert query(database, f"SELECT attempts FROM reevaluation_jobs WHERE id = '{failed_job}';") == 5

    expired = price("worker-final-expired-lease")
    once(database)
    expired_job = query(database, f"""
        UPDATE reevaluation_jobs j SET status = 'running', attempts = 5,
            lease_token = gen_random_uuid(), lease_until = clock_timestamp()
        FROM catalog_outbox e
        WHERE j.event_id = e.id AND e.source_id = '{expired}' AND j.spec_version_id = '{version}'
        RETURNING to_json(j.id);
    """)
    once(database)
    assert query(database, f"""
        SELECT json_build_array(status, attempts, last_error)
        FROM reevaluation_jobs WHERE id = '{expired_job}';
    """) == ["dead", 5, "lease_expired"]
    assert runs(database, expired_job) == 0


def main():
    with disposable_api() as (api, database, _):
        exercise_worker(api, database, *exercise_catalog(api, database))
    print("M5 worker fixture passed through T5.03.")


if __name__ == "__main__":
    main()
