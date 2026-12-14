# Physical label capture

Start with five distinct packaged products you already own, prioritizing peanut butter and protein bars sold in India. A different net quantity or pack count is a distinct trade item. Record the exact printed facts from one physical pack per capture.

## Capture the panels

| Panel | Include |
| --- | --- |
| Front | Brand, product name, variant, and enough of the package to identify it |
| Barcode | All digits and the barcode itself. Keep leading zeroes in the transcription |
| Ingredients | Full list in printed order and any adjacent allergen declaration, recorded separately |
| Nutrition | Entire table, units, serving size, basis such as per 100 g or per serving, and whether the values are as sold or prepared |
| Pack details | Net quantity, pack count, MRP and currency, batch or lot code, manufacture date and best-before date when printed |

Photograph the pack on a plain surface with diffuse light. Check focus and legibility at full size, especially folds, curved labels and embossed dates. Include an overlapping second frame if a panel wraps around the pack. Retake blurred photos and record absent or illegible fields as unknown. If two values are inconsistent, record both and flag the issue for review. Keep pack dates separate from capture dates.

## Record provenance and rights

Record the capture date, any time actually observed, and a broad location such as city and state. Keep exact addresses and coordinates out of the record. Frame the package only. Keep shoppers, faces, delivery labels, phone numbers, receipts and payment details out of the photos. If another person supplies images, record their permission and any limits in a private note. Document who took the photo and any approved reuse before marking it eligible for a public preview.

Keep originals and notes under the ignored `data/physical-captures/<capture-id>/` directory. Use panel filenames such as `front.jpg` and `nutrition-02.jpg`. Use these fields for each capture note.

| Field | What to record |
| --- | --- |
| Capture ID and observation | Local ID, capture date or timestamp, broad location |
| Pack identity | Brand, name, variant, market, printed GTIN, net quantity and count |
| Panels | Filename per panel, missing fields and legibility notes |
| Transcription | Exact ingredient order, nutrient values and units, preparation, reference basis, MRP, and printed batch/date text |
| Provenance and rights | Photographer or local contributor reference, collection permission, allowed uses, restrictions |
| Review | Observation ID once imported, reviewer, decision and outstanding questions |

Use a label transcription proposal to create a pending observation, then attach its panel images from that observation's private review page. Imported references identify evidence in the original record. Attachments add a sanitized copy for review. Check the raw and normalized claims against the photos, flag missing evidence, and approve only what the capture supports. A correction to a transcription uses the earlier observation as its comparison target.

For the first five-product pass, verify all five capture notes against their panels. Count complete and partial captures separately, with reasons for missing panels. Keep record-level notes in the ignored capture folder and report aggregate counts in the project log.
