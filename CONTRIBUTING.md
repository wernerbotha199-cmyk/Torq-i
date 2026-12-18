# Contributing to Torq-i™

Torq-i™ is a <>SA-iLabs™ product, maintained by Lead Machine Learning Research Developer Chris Botha.

Torq-i™ handles raw vehicle diagnostics: OBD-II modes $01, $06 and $09, hex decoding, CAN data and protocol parsing. Contributions are welcome. If you change the core, test against a real vehicle or a recorded `requests.json` in Demo mode.

1. Fork the repository and create a branch.
2. Run `cargo test` in `backend` and `npx @tauri-apps/cli@2 build` before you open a pull request.
3. Describe what you changed and how you tested it.

Contributions are accepted under the GNU General Public License v3.0, the same licence as the rest of Torq-i™ (see `LICENSE` and `NOTICE.md`).
