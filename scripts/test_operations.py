"""Exercise encrypted recovery and HTTPS staging with a synthetic catalog."""

import argparse
import json
import os
import shlex
import socket
import ssl
import subprocess
import sys
from contextlib import ExitStack, contextmanager
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.error import HTTPError, URLError
from urllib.parse import parse_qs, urlencode, urlsplit
from urllib.request import HTTPSHandler, ProxyHandler, Request, build_opener

from test_m1 import IMPORTS, LABELS, ROOT, disposable_api, fixture_png, proposals, wait_for_origin
from test_m4_prices import BINARY, FIXTURES
from test_m4_saved import SPECS, register
from test_m5_worker import eventually, key


def pg_env(database):
    uri = urlsplit(database)
    env = dict(os.environ)
    for name in ("PGPORT", "PGSERVICE", "PGSERVICEFILE", "PGPASSWORD", "PGOPTIONS"):
        env.pop(name, None)
    return dict(env, PGHOST=parse_qs(uri.query)["host"][0], PGUSER=uri.username, PGDATABASE=uri.path[1:])


@contextmanager
def empty_database(work):
    run(["initdb", "-D", work / "pg", "-U", "restore_fixture", "--no-locale", "--encoding=UTF8",
         "--auth-local=trust", "--auth-host=scram-sha-256"])
    run(["pg_ctl", "-D", work / "pg", "-l", work / "postgres.log", "-o", f"-h '' -k {shlex.quote(str(work))}", "-w", "start"])
    try:
        yield "postgresql://restore_fixture@localhost/postgres?" + urlencode({"host": str(work)})
    finally:
        run(["pg_ctl", "-D", work / "pg", "-m", "fast", "-w", "stop"])


def run(args, **options):
    return subprocess.run(args, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=True, **options).stdout


def seed(api):
    run_id = key()
    api.request(IMPORTS, role="import", body={"run_id": run_id, "source": "synthetic-restore", "source_name": "Recovery fixture"})
    row, = api.request(f"{IMPORTS}/{run_id}/batches", role="import", body={"batch_id": key(), "proposals": proposals()[:1]})["rows"]
    observation = row["observation_id"]
    image = api.request(f"{LABELS}/{observation}/images/panels/front", role="reviewer", method="PUT",
                        headers={"Content-Type": "image/png"}, body=fixture_png())["id"]
    api.decide(observation, "accept", "Verified fixture label")
    api.request(f"{LABELS}/{observation}/images/{image}/publication", role="reviewer", method="PUT",
                body={"approved": True, "reason": "Synthetic preview"}, expected=204)
    item = api.request("/v1/products/by-gtin/01020304")["id"]
    owner_key, owner = register(api)
    other_key, _ = register(api)
    contribution = api.request("/v1/contributions", headers=owner, expected=201, body={
        "item_id": item, "submission_key": key(), "notes": "Recovery test evidence", "consent": True,
    })["id"]
    private_image = api.request(f"/v1/contributions/{contribution}/images/panels/front",
                                headers={**owner, "Content-Type": "image/png"}, method="PUT", body=fixture_png())["id"]
    spec = json.loads((FIXTURES / "purchase-spec-v1.json").read_text())
    spec["name"] = "Restored private spec"
    saved = api.request(SPECS, headers=owner, expected=201, body={"submission_key": key(), "spec": spec})
    paths = {
        "public": f"/v1/evidence/{image}/preview",
        "private": f"/v1/contributions/{contribution}/images/{private_image}",
        "spec": f"/v1/specs/{saved['id']}",
    }
    expected = (api.request(paths["public"]), api.request(paths["private"], headers=owner))
    return owner_key, other_key, paths, expected


def recovery(work, database, target, evidence):
    identity, wrong = work / "identity", work / "wrong"
    for path in (identity, wrong):
        run(["age-keygen", "-o", path])
    recipient = run(["age-keygen", "-y", identity], text=True).strip()
    archive = work / "archive.age"
    restored = work / "restored-evidence"
    cmd = [sys.executable, ROOT / "scripts" / "backup.py"]

    def operation(action, database, archive, path, *options, expected=0):
        result = subprocess.run([*cmd, action, "--archive", archive, "--evidence", path,
                                 "--scratch", work, *options], env=pg_env(database), capture_output=True, text=True)
        assert result.returncode == expected, result.stderr
        return json.loads(result.stdout) if expected == 0 else None

    missing = work / "missing"
    missing.mkdir()
    operation("create", database, archive, missing, "--recipient", recipient, expected=1)
    assert not archive.exists()
    expected = operation("create", database, archive, evidence, "--recipient", recipient)
    assert expected == {"counts": {"items": 1, "published": 1, "observations": 2, "images": 2, "specs": 1},
                        "evidence_objects": 2}
    assert archive.read_bytes().startswith(b"age-encryption.org/v1")
    operation("restore", database, archive, restored, "--identity", identity, expected=1)
    operation("restore", target, archive, restored, "--identity", wrong, expected=1)
    damaged = work / "damaged.age"
    damaged.write_bytes(archive.read_bytes()[:-12])
    operation("restore", target, damaged, restored, "--identity", identity, expected=1)
    assert not restored.exists()
    assert operation("restore", target, archive, restored, "--identity", identity) == expected
    operation("restore", target, archive, work / "unexpected-evidence", "--identity", identity, expected=1)
    print(json.dumps(expected))
    return restored


def free_ports():
    with ExitStack() as stack:
        listeners = [stack.enter_context(socket.socket()) for _ in range(3)]
        for listener in listeners:
            listener.bind(("127.0.0.1", 0))
        return [listener.getsockname()[1] for listener in listeners]


@contextmanager
def running(command, env, log):
    with log.open("w") as output, subprocess.Popen(command, env=env, stdout=output, stderr=subprocess.STDOUT) as process:
        try:
            yield process
        finally:
            if process.poll() is None:
                process.terminate()
            process.wait(timeout=15)


def request(opener, origin, path, expected=200, *, method=None, headers=None, body=None):
    request = Request(origin + path, method=method, headers=headers or {}, data=body)
    try:
        result = opener.open(request, timeout=5)
    except HTTPError as error:
        result = error
    with result:
        assert result.status == expected, (path, expected, result.status)
        return result.read(), result.headers


def check_unmigrated(database, work):
    log = work / "raw-api.log"
    env = dict(os.environ, APP_ENV="staging", DATABASE_URL=database, API_BIND_ADDR="127.0.0.1:0", RUST_LOG="info")
    with running([BINARY], env, log) as api:
        origin = wait_for_origin(api, log)
        opener = build_opener(ProxyHandler({}))
        request(opener, origin, "/healthz")
        request(opener, origin, "/readyz", 503)


def staging(work, database, evidence, fixture, browser):
    owner_key, other_key, paths, previews = fixture
    api_port, web_port, edge_port = free_ports()
    origin = f"https://127.0.0.1:{edge_port}"
    tls = work / "cert.pem"
    tls_key = work / "cert-key.pem"
    run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
         "-subj", "/CN=127.0.0.1", "-addext", "subjectAltName=IP:127.0.0.1",
         "-keyout", tls_key, "-out", tls])
    env = dict(os.environ, DATABASE_URL=database, EVIDENCE_DIR=str(evidence), LABELDIFF_SITE=origin,
               LABELDIFF_TLS_CERT=str(tls), LABELDIFF_TLS_KEY=str(tls_key), LABELDIFF_BUILD_PROFILE="debug",
               LABELDIFF_API_PORT=str(api_port), LABELDIFF_WEB_PORT=str(web_port), LABELDIFF_EDGE_BIND="127.0.0.1",
               NOTIFICATION_MODE="off", OPENAI_API_KEY="", LABELDIFF_SPEC_MODEL="", RUST_LOG="info")
    opener = build_opener(ProxyHandler({}), HTTPSHandler(context=ssl.create_default_context(cafile=str(tls))))
    log = work / "staging.log"
    with running([sys.executable, ROOT / "scripts" / "staging.py"], env, log) as launcher:
        def reachable():
            assert launcher.poll() is None, "staging stopped before the gateway became ready"
            try:
                with opener.open(origin + "/healthz", timeout=1) as reply:
                    return reply.status == 200
            except (URLError, TimeoutError):
                return False

        eventually(reachable, timeout=20)
        request(opener, origin, "/readyz")
        def web_ready():
            try:
                with opener.open(origin + "/search", timeout=2) as reply:
                    return b"Peanut Butter" in reply.read()
            except (URLError, TimeoutError):
                return False
        eventually(web_ready, timeout=15)
        assert request(opener, origin, paths["public"])[0] == previews[0]
        request(opener, origin, paths["private"], 401)
        for path in ("/admin", "/admin/v1/review-tasks", "/internal/v1/import-runs", "/ops/metrics"):
            request(opener, origin, path, 404)

        def login(credential):
            _, headers = request(opener, origin, "/v1/consumer/session", 204, method="POST",
                                 headers={"Content-Type": "application/json", "X-LabelDiff-Consumer": "1"},
                                 body=json.dumps({"account_key": credential}).encode())
            cookie = headers["Set-Cookie"]
            assert "Secure" in cookie and "HttpOnly" in cookie and "SameSite=Strict" in cookie
            return {"Cookie": cookie.split(";", 1)[0]}

        owner, outsider = login(owner_key), login(other_key)
        assert request(opener, origin, paths["private"], headers=owner)[0] == previews[1]
        request(opener, origin, paths["private"], 404, headers=outsider)
        request(opener, origin, paths["spec"], 404, headers=outsider)
        body, headers = request(opener, origin, "/watchlist", headers=owner)
        assert b"Restored private spec" in body and headers["Cache-Control"] == "private, no-store"
        body, headers = request(opener, origin, "/watchlist", headers=outsider)
        assert b"Restored private spec" not in body and headers["Cache-Control"] == "private, no-store"
        request(opener, origin, "/v1/notifications", headers=owner)
        request(opener, origin, "/v1/notifications", expected=401)
        plain = build_opener(ProxyHandler({}))
        api = f"http://127.0.0.1:{api_port}"
        request(plain, api, "/admin/v1/review-tasks", 404)
        request(plain, api, "/internal/v1/import-runs", 404, method="POST")

        def drained():
            metrics = json.loads(request(plain, api, "/ops/metrics")[0])
            return metrics if all(metrics["queue"][name] == 0 for name in
                                  ("jobs_queued", "jobs_running", "outbox_pending")) else None

        metrics = eventually(drained, timeout=15)
        assert metrics["http"]["client_errors"] >= 3 and metrics["queue"]["jobs_dead"] == 0
        if browser:
            command = ["pnpm", "--dir", "web", "exec", "playwright", "test", "src/e2e/staging.spec.ts",
                       "--workers=1", f"--output={work}/playwright"]
            subprocess.run(command, env=dict(os.environ, LABELDIFF_STAGE_ORIGIN=origin,
                                             LABELDIFF_STAGE_FIXTURE_KEY=owner_key), cwd=ROOT, check=True)
    assert launcher.returncode == 0
    for marker in (owner_key, other_key, owner["Cookie"].split("=", 1)[1], database, "Recovery test evidence"):
        assert marker not in log.read_text()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--playwright", action="store_true")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="labeldiff-ops-") as temporary:
        work = Path(temporary)
        with disposable_api() as (api, database, evidence), empty_database(work) as target:
            fixture = seed(api)
            check_unmigrated(target, work)
            restored_evidence = recovery(work, database, target, evidence)
            staging(work, target, restored_evidence, fixture, args.playwright)
    print("Encrypted restore, TLS staging, private cache isolation, and queue metrics passed.")
