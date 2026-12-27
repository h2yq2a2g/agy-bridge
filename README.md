# <img src="web/icon.svg" width="30" height="30" align="absmiddle" alt="agy-bridge icon" /> agy-bridge

Use **Google Antigravity Desktop** with your own model providers (such as **CLIProxyAPI** or any Gemini `/v1beta`-compatible server) — or switch straight back to your Google account quota at any time — without patching Antigravity's app files.

`agy-bridge` runs as a single lightweight binary on your machine with a local web dashboard and system tray menu.

## Quick Start (Windows)

1. **Install:** Download `agy-bridge-setup-v1.0.33.exe` from [GitHub Releases](https://github.com/h2yq2a2g/agy-bridge/releases/latest) (optionally verify its hash against `SHA256SUMS.txt` using `Get-FileHash`) and run the installer.
   *(Windows SmartScreen may show a warning because release binaries are currently unsigned; verify the SHA-256 hash before continuing.)*
2. **Open the dashboard:** Launch **agy-bridge** from the Start Menu or system tray. Your browser opens `http://127.0.0.1:24190`.
   - Under **Providers**, add your remote Gemini `/v1beta` endpoint (default placeholder: `http://127.0.0.1:8317/v1beta` for local CLIProxyAPI) and click **Sync Models**.
   - Enable the models you want in Antigravity's menu or assign them to routing rules.
3. **Launch Antigravity:** Click **Launch Antigravity** in the dashboard (or run `agy-bridge launch`).

## Key Features

- **Instant `Remote` ↔ `Account` switching:** Flip the global mode from the Web UI or System Tray, or configure per-rule routes for specific model patterns (e.g. `*flash*, tab_*`), **Web Search** (Grounding), and catch-all (`*`).
- **Pure Gemini wire passthrough (`/v1beta`):** Preserves `contents`, `systemInstruction`, `tools`, `toolConfig`, `thought`/`thoughtSignature`, `usageMetadata`, and media. OpenAI/Anthropic translation and multi-account pooling stay in CLIProxyAPI.
- **Native Antigravity picker integration:**
  - Maps remote models into `MODEL_PLACEHOLDER_M334..M365` with spill capacity across `M800..M1650` (883 slots total).
  - Auto-groups thinking/effort variants (`-minimal`, `-low`, `-medium`, `-high`, `-xhigh`, `-max`) into native `groupedModels` submenus.
  - Injects opted-in **Orchestrator** and **Worker** roles (the `Executor` role in config/API) into Cloud Code, Business/PAYG (BAIC), and AICode experiment flags.
- **Global Context Window Limit:** Set an optional ceiling across models (default: `Unlimited` / `Auto`) in either **Hard Cap** mode (caps both defaults and dropdown presets) or **Soft Default** mode (starts new chats smaller while keeping larger presets such as `1M` selectable).
- **Silent auto-update (Windows installer builds):** Checks GitHub Releases `/releases/latest` (excluding prereleases), verifies `SHA256SUMS.txt`, waits until active chats are idle, and upgrades silently (`autoUpdate: true`).
- **Visual customization:** Optional **Antigravity Background** (PNG/APNG/JPG/WebP/GIF/MP4/WebM) and **Chat Mascot & Effects** (animated sprite/video plus particle overlays).
- **Local-first security:** Binds to loopback (`127.0.0.1:24190`), uses one-time auth cookie exchange with `Host`/`Origin` checks, encrypts API keys locally with AES-256-GCM, and keeps live traffic telemetry prompt-free.

## Configuration & Defaults

Config is stored in `config.json` inside your OS config directory (override with `AGY_BRIDGE_DATA_DIR`):

- **Windows:** `%APPDATA%\h2yq2a2g\agy-bridge\config\config.json`
- **Linux:** `${XDG_CONFIG_HOME:-~/.config}/agy-bridge/config.json`

### Menu, Update & Routing Defaults

| Setting (`config.json`) | Default | What it does |
| --- | --- | --- |
| `masterMode` | `"remote"` | Global mode (`remote` or `account`). |
| `autoUpdate` | `true` | Background SHA-256 verified silent upgrades on installed Windows builds. |
| `autoHookAntigravity` | `true` | Automatically relaunch and attach hooks if Antigravity starts directly. |
| `autoMapNative` | `true` | Auto-route native models 1:1 when a remote provider has the same ID. |
| `groupThinkingLevels` | `true` | Collapse effort variants into native submenu entries. |
| `hideMappedDuplicatesInPicker` | `true` | Hide duplicate remote entries when auto-matched to a native model. |
| `mirrorRemoteCatalog` | `true` | Hide unmatched Google-only chat models in Remote mode. |
| `hideBackgroundInPicker` | `true` | Hide utility models (`tab_*`, `*-sonar`, `*flash-lite*`) from the main picker. |
| `globalMaxContextWindow` | unset (`null`) | Optional token cap (`4,096`–`10,000,000`). |
| `globalContextCapMode` | `"hard_cap"` | `"hard_cap"` or `"soft_default"`. |

### Advanced Settings (Collapsed by Default)

Low-level launch endpoint overrides for troubleshooting:

| Setting (`config.json`) | Default | When to change |
| --- | --- | --- |
| `hookAicodeEndpoint` | `false` | Leave **OFF** so Voice Dictation stays direct on your Google account without gRPC TLS errors. Turn **ON** only if you force `USE_AICODE=1` (overrides `AICODE_ENDPOINT_URL` on launch). |
| `hookBaicodePredictionEndpoint` | `true` | Keep **ON** for custom model chat routing on Business/PAYG accounts. Turn **OFF** if Business Voice Dictation hits a gRPC TLS error (overrides `BAICODE_PREDICTION_ENDPOINT_URL` on launch). |

## Remote Environments (WSL2 & Linux SSH)

Open **Settings → Remote Environments (WSL2 & SSH)**:

- **WSL2:** One-click helper writes `networkingMode=mirrored` under `[wsl2]` in `%USERPROFILE%\.wslconfig` so WSL2 distros can reach `http://127.0.0.1:24190`.
- **Linux SSH:** Discovers hosts from Antigravity recent hosts and `~/.ssh/config`, installs the matching standalone headless Linux binary (`x86_64` or `aarch64`), transfers your configuration via `import-config`, and starts the remote service.

## Linux Headless Usage

Download `agy-bridge-linux-x86_64` or `agy-bridge-linux-aarch64` from [GitHub Releases](https://github.com/h2yq2a2g/agy-bridge/releases/latest), verify it with `SHA256SUMS.txt`, and run:

```bash
chmod +x agy-bridge-linux-x86_64
./agy-bridge-linux-x86_64 serve --no-tray
```

Note: headless Linux builds do not include a system tray or auto-updater.

## CLI Reference

Running `agy-bridge` with no subcommand defaults to `serve --open`. Set `RUST_LOG` (default: `info`) to adjust log verbosity.

| Command | Description |
| --- | --- |
| `agy-bridge serve [--open] [--no-tray] [--launch]` | Run the local proxy server (with system tray by default). `--open` launches the Web UI; `--no-tray` runs headless; `--launch` starts Antigravity once ready. |
| `agy-bridge launch` | Launch Antigravity Desktop wired to the local bridge using current settings. |
| `agy-bridge status` | Print detected Antigravity installation JSON and active `config.json` path. |
| `agy-bridge import-config` | Read a `BridgeConfig` JSON from stdin, encrypt secrets locally, and persist atomically. |

## Build from Source

Requires **Rust 1.88+** (Edition 2024).

```powershell
# Windows (with system tray)
cargo build --release --locked
.\target\release\agy-bridge.exe serve --open
```

```bash
# Linux (headless, no system tray dependency)
cargo build --release --locked --no-default-features
./target/release/agy-bridge serve --no-tray
```

```powershell
# Optional: package Windows installer (requires Inno Setup 6)
iscc /DAppVersion=1.0.33 installer\agy-bridge.iss
```

## License

[MIT](LICENSE)
