# Source and rights register

## Open Food Facts

| Item | Record |
| --- | --- |
| Source key | `open_food_facts` |
| Publisher and origin | Open Food Facts and its contributors. Use the [official food database Parquet export](https://huggingface.co/datasets/openfoodfacts/product-database). |
| Database and records | The database carries [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). The individual database contents carry [DbCL 1.0](https://opendatacommons.org/licenses/dbcl/1-0/). [Publisher licensing guide](https://openfoodfacts.github.io/documentation/docs/Product-Opener/api/tutorials/license-be-on-the-legal-side/) |
| Images | Open Food Facts lists [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) for contributed product photos. Packaging graphics, trademarks, and other rights may need separate review. This phase uses image references to measure completeness. Image downloads and display await review. [Publisher licensing guide](https://openfoodfacts.github.io/documentation/docs/Product-Opener/api/tutorials/license-be-on-the-legal-side/) |
| Attribution | Use “Contains information from Open Food Facts and its contributors, available under the Open Database License (ODbL) 1.0.” Link the source and license, and describe LabelDiff’s extraction and transformations when publishing an adapted database. |
| Local use and retention | A pinned snapshot may be profiled locally. Keep the snapshot, proposal JSONL, and record-level diagnostics under the ignored `data/` directory. Keep the URL, revision, hash, acquisition time, and aggregate report with the snapshot. Retain source data while its provenance is needed for the dry run and follow any applicable source restrictions. |
| Retrieval | Use the publisher's bulk export, record the exact Parquet revision and checksum, and reuse the local file for reruns. See the [publisher’s API guidance](https://openfoodfacts.github.io/openfoodfacts-server/api/) for any later decision to add API retrieval. |
| Publication and redistribution | **Pending.** Resolve the advertised attribution, database share-alike and access requirements, and compatibility with LabelDiff’s other source data before releasing any derived catalog or exporting source records. Evaluate image reuse independently. [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) |

The `open_food_facts` source is registered with a publication hold. Its proposals can be examined in the local review queue. The API rejects acceptance, correction, and barcode reassignment based on that source while the hold is active. Public reads also apply the hold to previously reviewed data. Use this canonical source key when integrating the dry-run output.

The release decision should record the reviewer, date, approved data and image uses, attribution placement, and how any share-alike obligations will be met. Raw product rows, images, and record-level reports stay outside Git. The repository uses synthetic fixtures for routine tests.

## User-supplied receipt observations

Only import receipts whose holder has given permission for the intended use of the extracted price observations. Keep an authorization note locally with the source, who granted permission, any permitted display scope or attribution, and the agreed restrictions. Pass an opaque reference for that note to `import-receipts`. This reference is tied to the source key. Keep raw receipts, payment details, names, addresses and account identifiers outside the input and Git.

Use the receipt's observation time, an evidenced price, and the available product and location context. Set availability to `unknown` where the evidence does not establish it at the observation time. The local importer accepts only normalized, user-supplied receipt records. Automated retailer collection requires a separately documented permission decision.

## Source registration

New label and price sources start on publication hold. The development namespaces `synthetic` and `synthetic-*`, synthetic prices, consented consumer submissions, and successful receipt sources with a recorded rights reference follow their dedicated review paths. A receipt batch retains any pre-existing hold on its source. Keep real captures in a distinct source and record the signed-off provenance, accepted use, and attribution before releasing its hold. The import token grants access to staging and review intake. Source-hold release is a separate authorization decision. [Rights and privacy release gate](release-privacy.md)
