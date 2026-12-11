# Home screen and top-level navigation shell (owned by #68)

`home_shell.dart` is the Home · Table · History shell: a bottom
`NavigationBar` on narrow layouts, a side `NavigationRail` at 720dp and
wider, and full-screen hand routes with a back arrow and no bar. Settings
is the ⚙ in the Home header (the settings screen itself is #82).

`recent_tables.dart` is the source Home reads recent tables from. It mirrors
the `ListMySessions` RPC in `dekki.card.v1` history, mapping each
`SessionSummary` phase onto a row (`PLAYING` → Rejoin, `BETWEEN_HANDS` →
Resume, `ARCHIVED` → View). Until the table service (#73) lands, the app
uses `FakeRecentTablesSource` in the dev flavor and
`EmptyRecentTablesSource` elsewhere, so no fake tables appear in production
builds. Swapping in the real call is a one-line change in `app.dart`.

When the cloud Recent tables list is unavailable, Home also shows the
tables hosted on this device with Resume (#576), through the
`LocalTablesFlow` hook in `home_shell.dart`; the local feature
implements it over the embedded host, and `app.dart` wires it where the
device can host.

`router.dart` (in `app/`) holds the `/j/<code>` invite route and the join
preview page; the create/join flow itself is #81.
