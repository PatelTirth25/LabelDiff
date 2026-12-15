# M6 operating cost and commercial discovery

## Cost baseline · 15 December 2026

| Measure | Observed | Still to measure |
| --- | --- | --- |
| Verified records per hour | 0 approved real records at the last catalog benchmark. Reviewer minutes were unrecorded, so throughput is unavailable. | Active transcription, independent review, adjudication, and correction time. |
| OCR | One private nutrition panel, 14 selected cells. PP-OCRv4 got 14/14 at 23 ms median per cell. Tesseract got 9/14 at 111 ms. Both ran locally with ₹0 provider charges. | Capture and crop time, review minutes, compute cost, and accuracy on more panels. |
| Evidence and backup | One private capture occupies 30,138,625 bytes locally, including five sanitized PNGs and five JPEG previews. In a separate disposable fixture, two evidence files used 11,901 bytes and the encrypted archive with the database dump used 186,011 bytes. Archive creation took 108.37 ms. | Hosted storage, retention copies, egress, and recovery cost at representative volume. |
| API | In the disposable fixture, GTIN lookup took 1.92 ms median (1.37–9.84 ms), and spec preview took 14.32 ms (8.73–30.84 ms). Each endpoint had 20 timed loopback requests after warm-up. The run made zero external provider requests and incurred ₹0 provider charges. | Hosted application and database bills, optional provider usage, and latency on the approved catalog. |
| Refresh | One fixture receipt imported in 22.28 ms and reached the inbox in 119.96 ms with the queue drained. An exact replay took 6.59 ms and left the inbox at one notification. | Time to obtain permitted observations, resolve mapping errors, maintain freshness, and handle retries. |
| Support | 0 beta participants and 0 observation weeks. Support time and incident rate are unavailable. | Active minutes for onboarding, support, corrections, and withdrawal requests. |

Run `make measure-m6` with the Nix shell tools (`age`, PostgreSQL 17, Rust, and uv) for the synthetic baseline. The script starts a disposable local database and API, disables provider calls, runs the timed requests, checks the receipt replay, and writes a temporary encrypted archive using a temporary identity. It prints aggregate counts and times. Machine timings vary. Hosted unit cost and human effort remain unmeasured. [OCR follow-up](quality-reports/2026-12-14.md#first-physical-capture-follow-up) · [Catalog benchmark](quality-reports/2026-12-15.md) · [Private beta status](private-beta.md)

### Log the first approved slice

Keep working records under ignored `data/`. Log the date, source or batch reference, category, activity, active staff minutes, completion status, and approved distinct trade items. Include time on rejected and unresolved reviews. For storage, API, and OCR usage, record the meter units and actual invoiced amount with currency and billing period. Count refresh attempts, accepted observations, replays, stale listings, and errors, along with support case counts and minutes. Record an unmeasured value as missing.

- Verified records per hour is `60 × distinct approved trade items ÷ active review minutes` for the same batch, including transcription and adjudication. Report the two inputs alongside the rate.
- Acquisition cost per approved item is the observed expenses and staff time at documented rates divided by the same batch's distinct approved items. Record recurring refresh and support costs separately by reporting period. Report actual hosting, OCR, and optional provider charges from bills when available. Preserve counts and costs when a denominator is zero and leave the rate undefined.

## Discovery candidates and outreach status

Ten organizations were researched from their public catalog pages. The tasks below are interview hypotheses. The research has produced **0 contact attempts, 0 conversations, and 0 buyer commitments**. Outreach requires an approved sender and channel. No public listing data was imported.

| Candidate | Role to approach | Catalog task to test |
| --- | --- | --- |
| Pintola | Brand catalog or packaging operations | Trace a pack-size revision and distinguish label MRP from a dated offer. [Official catalog](https://pintola.in/pages/revised-mrp-list) |
| Sundrop | Brand quality or product data | Compare nutrition declarations with different bases and retain the supporting panel reference. [Brand range](https://www.sundropbrands.com/peanut-butter.aspx) |
| MYFITNESS | Product data operations | Keep GTIN, pack, and variant mapping stable through label revisions. [Brand product page](https://myfitness.in/collections/all-products/products/myfitness-original-peanut-butter-crunchy) |
| The Whole Truth | Brand quality or catalog operations | Verify ingredient and nutrition changes across recipe revisions. [Brand collection](https://thewholetruthfoods.com/categories/protein-bars-pro) |
| Yoga Bar | Brand catalog operations | Distinguish single bars, multipacks, and variety packs in a feed. [Brand collection](https://www.yogabars.in/collections/bars) |
| RiteBite Max Protein | Brand quality or catalog operations | Route an evidence-backed variant correction to its owner. [Brand collection](https://maxprotein.in/collections/max-protein-bar) |
| BigBasket | Grocery catalog operations | Reconcile a retailer listing and the corresponding pack evidence. [Retailer example](https://bbnow.bigbasket.com/pd/40201401/the-whole-truth-protein-bars-peanut-butter-52-g/) |
| JioMart | Grocery catalog operations | Resolve discrepancies between a listing ID, supplier record, and GTIN. [Retailer example](https://www.jiomart.com/product/yogabar-enrobed-bars-chocolate-20g-power-up-protein-bars-mi7erp-18184636) |
| Blinkit | Grocery category or catalog operations | Track where and when an offer was observed, and decide when it is stale. [Retailer category](https://blinkit.com/cn/energy-bars/cid/175/2557) |
| Swiggy Instamart | Grocery catalog operations | Correct pack-size mismatches and define a freshness window for price observations. [Retailer example](https://www.swiggy.com/instamart/item/KSJ8ZLOGQM) |

### Interview and evidence log

Draft invitation for an approved sender to adapt before sending.

> I’m building LabelDiff, a tool that traces packaged-food catalog attributes back to label evidence. I’d like to understand how your team handles pack, ingredient, or nutrition changes today. Would you have 20 minutes to walk through one recent example? There’s no need to share private records or customer data.

1. Ask for the most recent catalog discrepancy, who detected it, and what downstream work it delayed or caused.
2. Ask how the team resolved it, how much time it took, and which field and evidence made the correction possible.
3. Ask which single attribute with provenance would be useful on its own, which team would use it, and what permissions and update frequency it would need.
4. Ask who owns the budget and how the team would evaluate a small manually delivered sample. Record a concrete follow-up only when the recipient agrees to it.

Log each actual attempt with date, organization, role, channel, and outcome such as `sent`, `declined`, `no reply by <date>`, or `completed`. For completed calls record the problem, the current workaround, any reported time or cost, the desired attribute, the permission constraints, and any agreed follow-up. Keep contact details and raw notes outside Git. Review evidence after ten conversations or documented attempts. Until then the commercial decision is to pause product development for this audience. [M6 decision](m6-decision.md)
