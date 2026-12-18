<div align="center">
  <img src="frontend/assets/images/torqi-badge-256.png" width="180" alt="Torq-i badge" />
  <h1>Torq-i™</h1>
  <b>Vehicle Intelligence by &lt;&gt;SA-iLabs™</b>
  <p><em>Know what your engine knows.</em></p>
  <p>Developed and contributed by: Lead Machine Learning Research Developer, Chris Botha</p>
</div>

## About

Torq-i™ is a Windows-native OBD-II diagnostics suite for ELM327 adapters. It's fast, works offline, and has built-in AI.

| Feature | What it does |
| --- | --- |
| Trouble codes | Reads stored, pending and permanent codes from every module, with freeze frames and shareable reports. |
| Code explanations | Optional AI explanations from Claude, OpenAI or Gemini, or from a local agent app. |
| Live data and graphs | Decodes standard OBD-II PIDs live and graphs up to four at once. |
| I/M readiness | Shows the status of the emissions monitors. |
| VIN decoding | Decodes a VIN offline, using a local copy of the NHTSA vPIC database. |
| MCP server | Lets AI agents (Claude Code, Claude Desktop, Cursor, VS Code, Codex, Gemini CLI) read the vehicle while you watch. |
| Demo mode | Replays recorded responses so you can try every screen without a car. |

## Install

Run `Torq-i_1.6.0_x64-setup.exe`. It installs for the current user, so it needs no admin rights, and it adds Start menu and desktop shortcuts.

## Build from source (Windows)

Prerequisites: Rust stable (MSVC), Visual Studio C++ build tools with a Windows SDK, WebView2, and Node.js.

```powershell
cd backend
npx --yes @tauri-apps/cli@2 build
```

The installer is written to `backend\target\release\bundle\nsis\`.

## Credits and licence

Torq-i™ is a modified version of [OBDium](https://github.com/provrb/obdium), © provrb and contributors, and is used under the GNU General Public License v3.0. Torq-i™ is distributed under the same licence (see `LICENSE` and `NOTICE.md`). Branding, logo and packaging are © 2026 &lt;&gt;SA-iLabs™.
