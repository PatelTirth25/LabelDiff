"""Create and restore encrypted, paired PostgreSQL and evidence backups."""

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import tarfile
from datetime import datetime, timezone
from pathlib import Path
from tempfile import TemporaryDirectory

OBJECT = re.compile(r"evidence/[0-9a-f]{64}\.(?:png|jpg)")
SUMMARY = """
SELECT json_build_object(
    'counts', json_build_object('items', (SELECT count(*) FROM trade_items),
        'published', (SELECT count(*) FROM catalog_products),
        'observations', (SELECT count(*) FROM observations),
        'images', (SELECT count(*) FROM observation_images),
        'specs', (SELECT count(*) FROM purchase_specs)),
    'checksums', coalesce((SELECT json_agg(DISTINCT encode(checksum, 'hex')
        ORDER BY encode(checksum, 'hex')) FROM observation_images), '[]')
);
"""


def run(*command, **options):
    return subprocess.run(command, check=True, **options)


def query(sql):
    return json.loads(run("psql", "-XqAt", "-w", "-v", "ON_ERROR_STOP=1", "-c", sql,
                          stdout=subprocess.PIPE, text=True).stdout)


def checksum(path):
    with path.open("rb") as data:
        return hashlib.file_digest(data, "sha256").hexdigest()


def object_names(summary):
    names = set()
    for digest in summary["checksums"]:
        if not re.fullmatch(r"[0-9a-f]{64}", digest):
            raise ValueError("Invalid evidence checksum in the backup manifest")
        for ext in ("png", "jpg"):
            names.add(f"evidence/{digest}.{ext}")
    return names


def create(args, scratch):
    if args.archive.exists():
        raise ValueError("Backup archive already exists")
    summary = query(SUMMARY)
    files = {}
    for name in sorted(object_names(summary)):
        source = args.evidence / Path(name).name
        if source.is_symlink() or not source.is_file():
            raise ValueError("A referenced evidence object is missing or is not a regular file")
        digest = checksum(source)
        if source.suffix == ".png" and digest != source.stem:
            raise ValueError("An original evidence object failed its checksum")
        files[name] = digest
    dump = scratch / "database.dump"
    run("pg_dump", "-w", "--format=custom", "--file", dump)
    manifest = scratch / "manifest.json"
    manifest.write_text(json.dumps({
        "format": 1, "created_at": datetime.now(timezone.utc).isoformat(), "summary": summary,
        "database_sha256": checksum(dump), "objects": files,
    }, sort_keys=True))
    with TemporaryDirectory(prefix=".labeldiff-backup-", dir=args.archive.parent) as temp:
        encrypted = Path(temp) / "archive.age"
        with subprocess.Popen(["age", "-r", args.recipient, "-o", encrypted], stdin=subprocess.PIPE) as cipher:
            try:
                with tarfile.open(fileobj=cipher.stdin, mode="w|") as bundle:
                    bundle.add(manifest, arcname="manifest.json")
                    bundle.add(dump, arcname="database.dump")
                    for name in files:
                        bundle.add(args.evidence / Path(name).name, arcname=name)
            finally:
                cipher.stdin.close()
            if cipher.wait():
                raise ValueError("Backup encryption failed")
        # Publish a complete encrypted file without overwriting any existing backup.
        with encrypted.open("rb") as data:
            os.fsync(data.fileno())
        os.link(encrypted, args.archive)
        directory = os.open(args.archive.parent, os.O_DIRECTORY)
        try:
            os.fsync(directory)
        finally:
            os.close(directory)
    print(json.dumps({"counts": summary["counts"], "evidence_objects": len(files)}))


def unpack(archive, scratch, identity):
    plaintext = scratch / "archive.tar"
    run("age", "-d", "-i", identity, "-o", plaintext, archive)
    evidence = scratch / "evidence"
    evidence.mkdir()
    seen = set()
    with tarfile.open(plaintext, "r:") as bundle:
        for entry in bundle:
            name = entry.name
            if (not entry.isfile() or name in seen
                    or (name not in {"manifest.json", "database.dump"} and not OBJECT.fullmatch(name))):
                raise ValueError("Unexpected backup archive member")
            seen.add(name)
            with bundle.extractfile(entry) as contents, (scratch / name).open("xb") as target:
                shutil.copyfileobj(contents, target)
    manifest = json.loads((scratch / "manifest.json").read_text())
    expected = object_names(manifest["summary"])
    if (manifest["format"] != 1 or set(manifest["objects"]) != expected
            or seen != expected | {"manifest.json", "database.dump"}
            or checksum(scratch / "database.dump") != manifest["database_sha256"]):
        raise ValueError("Backup manifest or database checksum did not match")
    for name, digest in manifest["objects"].items():
        if checksum(scratch / name) != digest or (name.endswith(".png") and Path(name).stem != digest):
            raise ValueError("Backup evidence checksum did not match")
    return manifest["summary"]


def restore(args, scratch):
    if args.evidence.exists():
        raise ValueError("Restore evidence directory must be new")
    empty = query("""
        SELECT to_json(NOT EXISTS (
            SELECT FROM pg_namespace WHERE nspname NOT IN ('public', 'information_schema')
                AND nspname NOT LIKE 'pg_%'
        ) AND NOT EXISTS (
            SELECT FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
            WHERE n.nspname = 'public'
        ) AND NOT EXISTS (SELECT FROM pg_extension WHERE extname <> 'plpgsql'));
    """)
    if not empty:
        raise ValueError("Restore requires a separate, empty PostgreSQL database")
    expected = unpack(args.archive, scratch, args.identity)
    shutil.copytree(scratch / "evidence", args.evidence)
    run("pg_restore", "-w", "--exit-on-error", "--single-transaction", "--no-owner", "--no-acl",
        "--dbname", os.environ["PGDATABASE"], scratch / "database.dump")
    if query(SUMMARY) != expected:
        raise ValueError("Restored counts or evidence references differ from the backup")
    print(json.dumps({"counts": expected["counts"], "evidence_objects": len(object_names(expected))}))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_subparsers(dest="action", required=True)
    for action in ("create", "restore"):
        command = mode.add_parser(action)
        command.add_argument("--archive", type=Path, required=True)
        command.add_argument("--evidence", type=Path, required=True)
        command.add_argument("--scratch", type=Path, required=True)
    mode.choices["create"].add_argument("--recipient", required=True)
    mode.choices["restore"].add_argument("--identity", type=Path, required=True)
    args = parser.parse_args()
    if not re.fullmatch(r"[A-Za-z0-9_.-]+", os.environ.get("PGDATABASE", "")) or not os.environ.get("PGHOST"):
        parser.error("Set PGDATABASE to an explicit database name and PGHOST to the intended server or socket")
    os.umask(0o077)
    try:
        with TemporaryDirectory(prefix="labeldiff-backup-", dir=args.scratch) as scratch:
            (create if args.action == "create" else restore)(args, Path(scratch))
    except (ValueError, OSError, subprocess.CalledProcessError, tarfile.TarError) as error:
        if isinstance(error, subprocess.CalledProcessError):
            parser.exit(1, f"Backup operation failed in {Path(error.cmd[0]).name}\n")
        parser.exit(1, f"Backup operation failed: {error}\n")


if __name__ == "__main__":
    main()
