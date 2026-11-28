# Dekki

Dekki is a design for persistent online and nearby card tables. A shared link lets players join a table that can host Hearts, Texas Hold’em, Big Two and Euchre over many hands.

- [Architecture and implementation order](docs/architecture.md)
- [Player and host flows](docs/user-flows.md)
- [Draft public protobuf API](api/dekki/card/v1/card_table.proto)
- [TLA+ models and configurations](spec)
- [Contributor workflow and GitHub CI](docs/development.md)
- [Cloud infrastructure policy](infra/README.md)

Codex, Claude Code and Gemini CLI share [AGENTS.md](AGENTS.md). GitHub Issues tracks work, pull requests carry changes, and GitHub Actions runs the checks. On Linux, install the optional RTK output filter with `bash scripts/install-rtk.sh`. Use `./scripts/rtk gain` for estimated output savings.
