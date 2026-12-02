# <img src="web/icon.svg" width="30" height="30" align="absmiddle" alt="agy-bridge icon" /> agy-bridge

Single-binary Rust local Gemini-wire proxy bridge and embedded web control plane for **Google Antigravity Desktop**.

Designed to pair cleanly with **CLIProxyAPI** (or any Gemini `/v1beta`-compatible remote) without injecting UI code into Antigravity's Electron `preload.js` or bundling Tauri/WebView.

## Features

- **Pure Gemini wire passthrough (`/v1beta`)**: preserves `contents`, `systemInstruction`, `tools`, `toolConfig`, `thought`/`thoughtSignature`, `usageMetadata`, and media; delegates OpenAI/Anthropic translation and multi-account pooling to CLIProxyAPI.
- **Instant `Account Quota` ↔ `Remote` switches**:
  - Global master mode toggle (Web UI + System Tray).
  - Per-rule switches for native models (e.g. `claude-opus-5-5*`, `gemini-4-neon*`), background models (`*flash*, tab_*`), **Web Search** (`requestType: "web_search"` / `googleSearch`), and catch-all (`*`).
- **Native Picker, Thinking Levels & Orchestrator**:
  - Injects remote models into `/v1internal:fetchAvailableModels` with deterministic `MODEL_PLACEHOLDER_M334..M365` slots.
  - Auto-groups effort variants (`-minimal`, `-low`, `-medium`, `-high`, `-xhigh`, `-max`) into native `groupedModels` `>` submenus.
  - Injects opted-in `Orchestrator` and `Executor` roles into both **Cloud Code** (`/v1internal:listExperiments`) and **AICode** (`:fetchConfig` → `experimentConfig.experimentFlags`).
- **Embedded Web UI + System Tray**: opens in your default browser on loopback (`127.0.0.1:24190`) with one-time auth cookie exchange, `Host`/`Origin` checks, local AES-256-GCM key encryption, and prompt-free live traffic telemetry.

## Quick Start

```powershell
cargo build --release
.\target\release\agy-bridge.exe serve --open
```

Or check detected Antigravity installation:

```powershell
.\target\release\agy-bridge.exe status
.\target\release\agy-bridge.exe launch
```

## License

[MIT](LICENSE)
