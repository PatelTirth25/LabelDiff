# Rights and privacy release gate

## Publication

| Source or data type | Technical gate | Release decision |
| --- | --- | --- |
| Open Food Facts | The source hold excludes its observations and barcodes from public views. The review queue remains local. | Resolve database attribution, redistribution, and share-alike. Review image and packaging permissions separately. |
| Physical captures and other newly registered label sources | Imported sources begin on hold. The reviewer also makes a separate per-image preview decision on an eligible accepted transcription. | Record permission for label facts and the preview conditions before clearing a hold. |
| Consumer contributions | The owner gives explicit submission consent. A reviewer controls public label facts. Notes and photos are private. | The release owner must approve the consent text, withdrawal handling, and escalation process. |
| Receipt price imports | The local batch command ties the source to a documented rights reference. Unregistered price sources start on hold. Held facts cannot override an eligible offer or barcode. | Retain permission for the intended use of extracted values. Exclude original receipts, payment and account details. |
| Synthetic fixtures | The `synthetic` and `synthetic-*` label namespaces and synthetic price records exist for development and tests. | Select a release catalog without synthetic records. |

[Source and rights register](source-rights.md) · [Open Food Facts licensing guidance](https://openfoodfacts.github.io/documentation/docs/Product-Opener/api/tutorials/license-be-on-the-legal-side/)

## Account data lifecycle

Owner routes serve contributions, private images, saved specs and evaluations, watched items, notifications, and digest settings under the consumer session. Private responses use `no-store`. The service stores a hash of the account key. Raw review notes, source references, and original package uploads are excluded from the public product response. JPEG and PNG bytes are decoded and re-encoded with metadata removed, then saved outside the public asset directory. Reviewers reach them through an authenticated route.

An owner can delete the account from the watchlist. The transaction clears the credential, deletes specs and match data, scheduled jobs, watchlist rows, notifications, and digest settings and delivery history. It detaches contributions, removes private notes and image links, and withdraws published claims from those contributions and versions that inherit them. Every session for the deleted account loses access. The operation retains a disabled account tombstone and withdrawn canonical observation/review records for provenance. The service also retains the inaccessible content-addressed files until an operator can remove files with no remaining references, including backup copies.

Existing owner routes provide individually scoped reads of private records. A portable export bundle, automated private file purge, backup retention, and deletion propagation to backups still need an operational policy and verification before a beta release. Confirm authorized retention for the remaining audit records, legal request handling, contact details for the service, and provider processing terms for optional drafting and email. Review the applicable Indian DPDP provisions and their staged commencement with the release owner. [MeitY DPDP materials](https://www.meity.gov.in/documents/act-and-policies/digital-personal-data-protection-rules-2025-gDOxUjMtQWa?pageTitle=Digital-Personal-Data-Protection-Rules-2025) · [Commencement notification](https://www.meity.gov.in/static/uploads/2025/11/c56ceae6c383460ca69577428d36828b.pdf#page=2)
