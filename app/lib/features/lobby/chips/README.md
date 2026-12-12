Host chips UI (owned by #100).

- `chip_adjustment.dart` — pure drafts for `AdjustStack`,
  `BulkAdjustStack` and `set_default_stack`, with the validation the
  #63 engine enforces where the client can know the answer (reason
  required, non-zero amount, sign matches the kind, new balance at or
  above zero), plus the top-up-below batch builder and ledger kind
  labels. `TableChipLimits` mirrors the table maximum and issued-chip ceiling
  from `SessionView.chip_limits`, so an over-limit grant, bulk batch or
  default stack is explained before it is sent; without the field the
  server's refusal is the answer. Authority (who may adjust) is still
  checked only at commit.
- `host_chips_sheet.dart` — the "Host: adjust chips" mockup: default
  stack, per-member edits showing before / signed change / after with
  a required reason, and bulk top-up through a review list. Disabled
  during a hand, with a note on when chips become available again —
  except Reset chips (#286), which stays available mid-hand and
  restores every funded member's stack to the default stack. The sheet
  sends nothing itself: `onSubmit` hands each drafted
  `ApplyCommandRequest` to the caller (the lobby's `_submit`), which
  owns retry and conflict handling. Opened from the lobby's table menu
  (`LobbyScreen`, #286).
- `chip_ledger_sheet.dart` — the "Out of chips" mockup: one member's
  ledger rows from `ListChipEntries` (awards, refunds, host
  adjustments, contributions), each with its signed change and balance
  after; a zero stack shows the out-of-chips note next to the balance.
  The server returns only the viewer's own rows.
- `chip_ledger_client.dart` — the Connect client for
  `ListChipEntries`, following `api/transport/catalog_client.dart`.

No TLA+ model is needed for this feature: it presents modelled state
and sends the commands #63 already models (`spec/ChipLedger.tla`).

Couplings, recorded not papered over:

- Chip amounts format with the lobby's `formatChips`
  (`../lobby_view_model.dart`), not open PR #263's duplicate
  `formatSwitchChips` in `features/table/switch/switch_preview.dart`
  — the two must agree, per #263's own note; if the lobby formatter
  ever moves, this sheet follows it.
- In `LobbyScreen`, the viewer's Stack row opens `showChipLedgerSheet`
  when the caller supplies an authenticated `chipLedgerSource` (#100).
  The Connect client is `fetchChipEntries`. In the table menu, Chips
  opens the host chips sheet (#286). Its Reset chips action stays
  available mid-hand.
- The mockup's "Ask the host for chips" action has no wire command:
  no chip-request API exists on `main`, so the ledger sheet shows the
  out-of-chips note and no dead button. A request path (command or
  out-of-band message) is a follow-up on #100.
