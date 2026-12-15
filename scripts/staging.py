"""Run one loopback API, worker and Node server behind the TLS staging gateway."""

import os
import signal
import subprocess
from pathlib import Path
from time import monotonic, sleep
from urllib.error import URLError
from urllib.parse import urlsplit
from urllib.request import ProxyHandler, build_opener

ROOT = Path(__file__).resolve().parents[1]
API = ROOT / "rust" / "target" / "release" / "labeldiff-api"
CONFIG = ROOT / "infra" / "Caddyfile"


def required(env, name):
    if not env.get(name):
        raise ValueError(f"Set {name} before starting staging")
    return env[name]


def wait_ready(api, origin):
    deadline = monotonic() + 15
    client = build_opener(ProxyHandler({}))
    while api.poll() is None and monotonic() < deadline:
        try:
            with client.open(origin + "/readyz", timeout=2) as answer:
                if answer.status == 200:
                    return
        except (URLError, TimeoutError):
            sleep(0.15)
    raise RuntimeError("The staging API did not become ready. Check connectivity and migration compatibility.")


def main():
    env = dict(os.environ)
    required(env, "DATABASE_URL")
    required(env, "EVIDENCE_DIR")
    for var in ("LABELDIFF_TLS_CERT", "LABELDIFF_TLS_KEY"):
        required(env, var)
    origin = urlsplit(required(env, "LABELDIFF_SITE"))
    if (origin.scheme != "https" or not origin.hostname or origin.username is not None
            or origin.password is not None or origin.path or origin.query or origin.fragment):
        raise ValueError("LABELDIFF_SITE must be an HTTPS origin without a trailing slash")

    api_port = int(env.get("LABELDIFF_API_PORT", "8081"))
    web_port = int(env.get("LABELDIFF_WEB_PORT", "3001"))
    if any(not 1024 <= port <= 65535 for port in (api_port, web_port)) or api_port == web_port:
        raise ValueError("Choose distinct API and web ports between 1024 and 65535")
    api_addr, web_addr = f"127.0.0.1:{api_port}", f"127.0.0.1:{web_port}"
    env.update(
        APP_ENV="staging", API_BIND_ADDR=api_addr, API_INTERNAL_ORIGIN=f"http://{api_addr}",
        LABELDIFF_API_UPSTREAM=api_addr, LABELDIFF_WEB_UPSTREAM=web_addr,
        HOST="127.0.0.1", PORT=str(web_port), ORIGIN=origin.geturl(),
        WEB_ORIGIN=origin.geturl(), BODY_SIZE_LIMIT="6M",
    )
    for token in ("INTERNAL_IMPORT_TOKEN", "REVIEWER_TOKEN", "LABELDIFF_TEST_PROVIDER"):
        env.pop(token, None)
    binary = ROOT / "rust" / "target" / env.get("LABELDIFF_BUILD_PROFILE", "release") / "labeldiff-api"
    if binary not in {API, ROOT / "rust" / "target" / "debug" / "labeldiff-api"}:
        raise ValueError("Use release or debug as LABELDIFF_BUILD_PROFILE")
    database_secrets = ("DATABASE_URL", "EVIDENCE_DIR", "OPENAI_API_KEY", "RESEND_API_KEY")
    edge_env = {key: value for key, value in env.items() if key not in database_secrets}
    subprocess.run(["caddy", "validate", "--config", CONFIG, "--adapter", "caddyfile"],
                   cwd=ROOT, env=edge_env, check=True)
    children = []
    stopping = False

    def stop(*_):
        nonlocal stopping
        stopping = True
        # Interrupt startup as well as the steady-state supervisor loop.
        raise KeyboardInterrupt

    for signum in (signal.SIGINT, signal.SIGTERM):
        signal.signal(signum, stop)

    def start(command, child_env):
        process = subprocess.Popen(command, cwd=ROOT, env=child_env)
        children.append(process)
        return process

    try:
        wait_ready(start([binary], env), env["API_INTERNAL_ORIGIN"])
        start([binary, "worker"], env)
        start(["node", ROOT / "web" / "build"], edge_env)
        start(["caddy", "run", "--config", CONFIG, "--adapter", "caddyfile"], edge_env)
        while all(process.poll() is None for process in children):
            sleep(0.25)
        return 1
    except KeyboardInterrupt:
        return 0 if stopping else 1
    finally:
        for process in reversed(children):
            if process.poll() is None:
                process.terminate()
        for process in reversed(children):
            try:
                process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (RuntimeError, ValueError, OSError, subprocess.CalledProcessError) as error:
        raise SystemExit(str(error)) from None
