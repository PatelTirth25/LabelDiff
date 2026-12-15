# Private beta protocol and intake status

As of 15 December 2026 the study has **0 enrolled participants and 0 observation weeks**. Weekly return and usefulness have no denominator. The local staging fixture measures technical behavior using synthetic accounts. It does not contribute study observations.

## Before recruitment

Approve the release catalog and consent and retention procedures, provision the approved staging host, and complete the T6.01 real-catalog benchmark. There are currently zero eligible published real records. The existing physical observation needs review, and the Open Food Facts baseline remains on hold. [Quality benchmark](quality-reports/2026-12-15.md) · [Rights and privacy gate](release-privacy.md)

Invite 20–30 interested grocery shoppers through approved channels. Use an opt-in notice explaining the duration, scope of the catalog, diary measures, data retention, withdrawal and support contact. Explain how the participants can report an incorrect label or unusable result. Keep contact details separate from the study diary. Use participant codes in the diary and leave names, searches, photos, account keys, emails, and individual receipt data out of it.

## Measure

Collect a short diary once per week. A visit means a distinct session where the participant used the app. Count a search as useful only when the participant confirms it helped them locate or rule out a product. Count completed spec saves, subsequent observed matches for the same spec on a later visit, and submitted data corrections. Ask how many notifications the participant saw and how many helped them decide or check a change. These are opt-in self-reported counts.

Week zero starts on the published cohort start date. Weekly return uses participants with at least one visit in week zero and reports confirmed returns, reported no visits, and missing follow-ups separately. Leave incomplete weeks out of totals. Track reliability reports in a separate local register, grouped by blocked flow and category with severity, verification, and fix status. Prioritize blocked sign-in, incorrect identity or prices, and widespread missing catalog coverage before smaller interface changes.

## Local diary format

Keep this file under ignored `data/`. The example is synthetic.

```json
{
  "cohort_start": "2026-12-01",
  "through": "2026-12-14",
  "participants": ["p01"],
  "diaries": [
    {"participant":"p01","week":0,"visits":2,"searches":2,"useful_searches":1,"spec_saves":1,"repeat_matches":0,"corrections":0,"notifications_seen":0,"notifications_useful":0},
    {"participant":"p01","week":1,"visits":1,"searches":0,"useful_searches":0,"spec_saves":0,"repeat_matches":1,"corrections":0,"notifications_seen":1,"notifications_useful":1}
  ]
}
```

```sh
python3 scripts/beta_report.py data/beta/diaries.json
```

Share aggregate numerator and denominator counts after the study, with missing-data counts and limits. The scope ends at these observed outcomes and prioritized reliability fixes.
