# 0003 — OCR candidate provenance

## Context

OCR output needs a traceable crop and a review decision. A candidate may be incomplete or inaccurate and must follow the same acceptance path as other evidence.

## Decision

Extend proposal v1 with optional OCR candidate metadata. The existing import transaction stores the candidate separately from the label snapshot. Rust verifies that each source image belongs to the same source record and trade item. The reviewer retrieves a bounded crop through the existing private reviewer session. The proposal preserves raw OCR and any transcription edit note. Approval, rejection, and correction use the existing audited decisions.

## Alternatives considered

An OCR worker and queue would automate orchestration before the real capture evidence establishes its value. Storing OCR text directly as accepted label data would bypass the evidence review boundary.

## Consequences

Existing producers can omit OCR metadata. OCR provenance stays outside material label fingerprints. OCR proposals and manual edits create pending observations. Existing review and publication rules decide which normalized values become public.
