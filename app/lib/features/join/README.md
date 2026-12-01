Create, share, and join table flows (owned by #81).

- `invite_code.dart` — Crockford code normalization, formatting and join
  links; mirrors `InviteCode::parse` in `crates/invite`.
- `invite_resolution.dart` — `ResolveInvite` / `CreateSession` /
  `JoinSession` interfaces, preview model and failure reasons, plus the
  dev fakes and the unavailable services used outside dev.
- `invite_sharing.dart` — the share-sheet message and `InviteSharer`.
- `join_page.dart` — join with code: entry, preview, guest name, join,
  invalid/rate-limited/unavailable handling.
- `share_invite_page.dart` — share sheet, copy code and QR.
- `../home/create_table_page.dart` — create table (name or default,
  Online or Nearby; Nearby arrives with #31).

The service binding lands with the table service (#73): until then the
dev flavor uses `FakeInviteServices` and other flavors report the flows
unavailable. Codes are never logged, and never sent to analytics or
crash reports.
