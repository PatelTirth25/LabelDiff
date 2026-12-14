# 0006 — Barcode scanning and consumer contributions

## Decision

Load ZXing when a shopper starts the camera. Decode retail EAN-8, EAN-13, UPC-A and ITF-14 in the browser and pass the digits through the same read-only lookup as manual entry. The Rust GTIN type validates check digits. The browser shuts down the camera on a match, cancel, or navigation. Camera frames stay in the browser. [ZXing browser layer](https://github.com/zxing-js/browser) · [Camera access requirements](https://developer.mozilla.org/en-US/docs/Web/API/MediaDevices/getUserMedia)

For the local consumer flow, issue a random account key once and persist its hash with the account UUID. Reuse `tower-sessions` with an eight-hour opaque session and a separate consumer cookie. The local API binds to loopback. SvelteKit forwards only the consumer cookie, checks form origins, and sets the browser cookie `HttpOnly`, `SameSite=Strict` and `Secure` over HTTPS. Axum requires a custom header for mutations. Restarting Axum clears sessions. The account key can sign in again. [OWASP CSRF guidance](https://cheatsheetseries.owasp.org/cheatsheets/Cross-Site_Request_Forgery_Prevention_Cheat_Sheet.html)

A contribution targets a published trade item. A correction can reference an exact reviewed version and inherit that observation's reviewed claims. Rust validates the package quantity against trade item identity and appends a pending observation, any typed claims and the consent record in one transaction. Retrying the same owner and submission key returns the original observation when the payload matches. Free-text notes remain private. A report without typed label changes can be reviewed and closed without publishing a version.

Attach up to one JPEG or PNG per panel while a submission is pending. Rust reuses the private image sanitizer and file store. Owner reads are scoped to both the submission and the attachment. Reviewers access the images through the existing inbox and review pages. Contribution photos stay private under the recorded consent even when the reviewer publishes label facts. The file store writes before the attachment transaction, so a failed attachment can leave an unreferenced file.

## Consequences

Local account keys avoid storing email addresses or requiring mail delivery. A lost key prevents sign-in after the session ends. The contribution form handles observed pack quantity and ordered ingredients as structured claims and routes other observations to reviewers as notes. Scan failures preserve manual entry and access to name search. The Playwright package runs the M3 browser fixture with synthetic product, photo, and camera data.
