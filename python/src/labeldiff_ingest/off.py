"""Profile and map a local Open Food Facts Parquet snapshot."""

import argparse
import json
from pathlib import Path

import duckdb

from .off_adapter import run_dry_run
from .off_snapshot import SnapshotError, SnapshotRef, profile_snapshot


def positive_limit(value: str) -> int:
    limit = int(value)
    if limit < 1:
        raise argparse.ArgumentTypeError("limit must be at least 1")
    return limit


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    profile = commands.add_parser("profile", help="Inspect the Parquet schema and compute aggregate completeness")
    dry_run = commands.add_parser("dry-run", help="Write locally validated proposal JSONL and a count report")
    for command in (profile, dry_run):
        command.add_argument("snapshot", type=Path, help="Local Parquet file")
        command.add_argument("--manifest", required=True, type=Path, help="Snapshot provenance and expected SHA-256 JSON")
    dry_run.add_argument("--output", required=True, type=Path, help="Directory for proposals, issues, and the report")
    dry_run.add_argument("--validator", type=Path, default=Path("rust/target/debug/labeldiff-api"))
    selection = dry_run.add_mutually_exclusive_group()
    selection.add_argument("--limit", type=positive_limit, default=100, help="First N India rows, with launch-category rows first (default: 100)")
    selection.add_argument("--all", action="store_true", help="Process the full India launch-category slice")
    args = parser.parse_args()
    try:
        snapshot = SnapshotRef.read(args.manifest)
        if args.command == "profile":
            report = profile_snapshot(args.snapshot, snapshot)
        else:
            report = run_dry_run(args.snapshot, snapshot, args.output, args.validator, None if args.all else args.limit)
    except (SnapshotError, duckdb.Error, OSError) as error:
        parser.exit(1, f"OFF {args.command}: {error}\n")
    print(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
