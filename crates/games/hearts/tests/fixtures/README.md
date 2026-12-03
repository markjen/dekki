# Hearts replay fixtures

`pass-left.txt` records a complete first hand with four passes.
`hold.txt` records a complete fourth hand with no pass.

The seed reproduces the deal. Lines starting with `pass` or `play` record
the seat and cards supplied to the engine. Lines starting with `>` capture
public and per-seat views at the deal, the opening action, phase changes,
and the middle of the first trick. The rail must have no private cards or
legality entries. Each player must see only their own cards and the same
public projection as the rail.

The standard Rust test suite replays the recorded actions, without
asking the timeout policy to choose them. Run
`crates/games/hearts/tests/fixtures/regenerate.sh` from the repository
root to record both hands again using the timeout policy. Review the
fixture diff for changes to legal cards, public state, and scores.
