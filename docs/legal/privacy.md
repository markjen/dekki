# Privacy Policy

> **Status: Draft pending legal review.** Do not publish to production or app stores until reviewed by legal counsel, updated with owner-confirmed retention periods (#70), crash-reporting details (#101), and the final domain (#53) and support mailbox.

## 1. What we collect

Depending on how you use Dekki, we process the following categories of data, aligned with the system design in [Architecture](../architecture.md):

- **Account and guest identifiers:** pseudonymous guest IDs and, if you sign in, account identifiers and basic profile metadata from your chosen identity provider (such as email address or provider subject ID via Google Identity Platform).
- **Display names and table membership:** the display name you choose at a table, your seat/rail state, and your role (member, acting leader, or owner).
- **Gameplay and play-chip history:** committed table events, hand records, scores, and append-only play-chip ledger entries needed to render tables, recover from disconnects, and display hand/chip history.
- **Diagnostics and crash data:** redacted operational logs and crash reports used to keep the service reliable. Private hand cards, invite secrets, and raw authentication tokens are redacted from logs.

## 2. Cloud tables vs. local (LAN / Nearby) tables

- **Cloud tables** store table state, event logs, and account metadata on our cloud infrastructure.
- **Local LAN and Nearby tables** store table state on the local host device (SQLite) and exchange messages directly over the local network or platform Nearby transport. Dekki cloud servers do not receive local table hands or local chat/metadata unless you explicitly use a cloud feature.

## 3. How we use data

We use the data above solely to:

- authenticate players, enforce hidden-card visibility, and run card tables;
- sync state across devices and recover cleanly after disconnects;
- prevent abuse (such as rate-limiting invite lookups and handling safety reports);
- diagnose crashes and maintain service reliability.

We do **not** sell your personal information or use gameplay data for third-party advertising.

## 4. Subprocessors

Cloud tables and the web application rely on the following infrastructure processors:

- **Google Cloud** (Cloud Run, Cloud Firestore, Cloud KMS, Cloud Tasks, Cloud Logging / Monitoring) for application hosting, durable storage, key management, timers, and redacted telemetry.
- **Firebase** (Firebase Hosting and Google Cloud Identity Platform / Firebase Authentication) for web hosting and sign-in.

## 5. Retention and account deletion

- Retention windows for inactive guest sessions, archived tables, hand history, and redacted operational logs are governed by the project's retention and erasure policy (tracked in issue #70; exact durations to be confirmed before public launch).
- You can request deletion of your account directly in the app or on the web deletion page (tracked in issue #97). Deleting an account removes your sign-in credentials and personal identifiers while preserving table integrity for other players in accordance with the retired-member policy.

## 6. Security

Dekki enforces server-side card visibility projections, TLS in transit (including pinned certificates for local pairing), HMAC-indexed invite codes, and encryption at rest on managed cloud storage.

## 7. Contact

For privacy or data-deletion questions, see [Support](support.md).
