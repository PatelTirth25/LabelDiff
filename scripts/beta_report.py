"""Summarize consented, pseudonymous private-beta diaries from a local JSON file."""

import argparse
import json
import re
from datetime import date, timedelta
from pathlib import Path

COUNTS = ("visits", "searches", "useful_searches", "spec_saves", "repeat_matches",
          "corrections", "notifications_seen", "notifications_useful")
PARTICIPANT = re.compile(r"p[0-9]{2,4}")


def summarize(data):
    if set(data) != {"cohort_start", "through", "participants", "diaries"}:
        raise ValueError("Use the beta diary file format")
    start = date.fromisoformat(data["cohort_start"])
    through = date.fromisoformat(data["through"])
    if through < start:
        raise ValueError("The reporting date predates the cohort")
    weeks = ((through - start).days + 1) // 7
    if weeks > 12:
        raise ValueError("The beta report supports up to 12 complete weeks")
    participants = data["participants"]
    if (len(participants) != len(set(participants))
            or any(not PARTICIPANT.fullmatch(code) for code in participants)):
        raise ValueError("Use one unique pseudonymous code per consented participant")
    diary = {}
    for row in data["diaries"]:
        if set(row) != {"participant", "week", *COUNTS} or row["participant"] not in participants:
            raise ValueError("Invalid or unconsented diary entry")
        week = row["week"]
        identity = row["participant"], week
        if type(week) is not int or not 0 <= week <= weeks or identity in diary:
            raise ValueError("Unexpected or duplicate participant-week")
        if any(type(row[field]) is not int or row[field] < 0 for field in COUNTS):
            raise ValueError("Use nonnegative whole counts")
        if row["useful_searches"] > row["searches"] or row["notifications_useful"] > row["notifications_seen"]:
            raise ValueError("Useful events must be a subset of the reported events")
        diary[identity] = row

    baseline = {code for code in participants if diary.get((code, 0), {}).get("visits", 0) > 0}
    partial_week = any(week == weeks for _, week in diary)
    summary = []
    for week in range(weeks):
        entries = {code: diary[code, week] for code in participants if (code, week) in diary}
        observed = set(entries) & baseline
        totals = {field: sum(row[field] for row in entries.values()) for field in COUNTS}
        summary.append({
            "week": week,
            "start": (start + timedelta(weeks=week)).isoformat(),
            "submitted_diaries": len(entries),
            "missing_diaries": len(participants) - len(entries),
            "return": ({
                "active_in_week_zero": len(baseline),
                "observed_returned": sum(entries[code]["visits"] > 0 for code in observed),
                "reported_no_visit": sum(entries[code]["visits"] == 0 for code in observed),
                "missing_followups": len(baseline - observed),
            } if week else None),
            "totals": totals,
        })
    return {"consented_participants": len(participants), "through": through.isoformat(),
            "partial_week_excluded": partial_week, "weeks": summary}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("diary", type=Path)
    args = parser.parse_args()
    try:
        result = summarize(json.loads(args.diary.read_text()))
    except (ValueError, TypeError, OSError) as error:
        parser.exit(1, f"Beta report could not be generated: {error}\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
