# 0002 — Review flags and local evidence images

## Context

A partial label review can remain pending while the reviewer requests better evidence. Label images may contain metadata or content that should stay private. Several observations can use the same image while having different permissions.

## Decision

Store a partial-review flag as an immutable record alongside the existing terminal review decision. Reuse the reviewed observation and version links for transcription corrections. Show the original claim, inherited provenance, canonical value and domain diff on the private label review page.

Use the local filesystem for sanitized image bytes and PostgreSQL for observation links and rights decisions. Decode bounded JPEG and PNG uploads, apply orientation, flatten transparency and encode pixels into PNG for private review and reduced JPEG for public previews. Key the files by SHA-256 of the sanitized PNG. Use opaque observation and image identifiers in requests. The public preview check requires a separate rights decision on the link and an active, accepted label transcription from a source eligible for publication.

## Alternatives considered

Storing image bytes in PostgreSQL would allow a single database transaction at the cost of putting large files in database backups. Serving originals would expose unnecessary metadata and give the public endpoint broader file access. A managed object store is a later deployment choice.

## Consequences

Write both files atomically before linking the observation. A database failure can leave unreferenced content on disk. Repeated uploads reuse the same files, and an approval for one link does not authorize any equivalent upload under a different link. The reviewer can revoke approval, and corrected observations or sources on hold lose public eligibility. Backups must cover PostgreSQL and the private evidence directory.
