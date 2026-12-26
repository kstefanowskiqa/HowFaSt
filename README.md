# HowFaSt

[![CI](https://github.com/kstefanowskiqa/HowFaSt/actions/workflows/ci.yml/badge.svg)](https://github.com/kstefanowskiqa/HowFaSt/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

**How Fast and Steady** — a lightweight desktop network speed and stability diagnostic tool built with **Tauri v2**, a native **Rust** telemetry engine, local **SQLite** history, and a zero-rerender **HTML5 Canvas** oscilloscope UI.

Instead of measuring peak bandwidth alone, HowFaSt measures how your connection behaves under full saturation: **Bufferbloat** (Idle vs. Loaded Download/Upload RTT), **Jitter**, **Probe Loss**, and **TCP Retransmissions**.

## Screenshots

| OLED Dark (`LIVE`) | White-Beige Light (`LIVE`) |
| :---: | :---: |
| ![HowFaSt OLED Dark](docs/screenshot-oled.png) | ![HowFaSt White-Beige Light](docs/screenshot-beige.png) |

![HowFaSt History & Trend](docs/screenshot-history.png)

## Features (`v0.2.0`)

* **Dual Measurement Engines**
  * **M-Lab NDT7** — Single-stream WebSocket/TLS test via M-Lab Locate v2 with server-reported `TCPInfo` (real TCP retransmission rate and `MinRTT`).
  * **LibreSpeed** — Multi-stream HTTP test (4 / 6 / 8 parallel streams, 4 MiB upload payloads) with automatic latency ranking, manual node picker, and **Custom URL** support for local LAN/Wi-Fi self-hosted LibreSpeed instances.
* **Bufferbloat & Steadiness Grading (`A+` to `F`)**
  * Parallel 10 Hz HTTP Keep-Alive RTT prober running across Idle, Download, and Upload phases.
  * Computes median latency delta (`Loaded - Idle`), jitter, probe timeout rate, and a composite Steadiness Grade.
* **Connection Layer Diagnostics & Privacy Mode**
  * Detects active network interface (`Ethernet` / `Wi-Fi` / `Virtual/VPN`), link speed, system DNS lookup latency, and ISP / ASN.
  * Public IP is **masked by default** (`•••.•••.•••.•••`) in both the UI and copied Text/JSON reports, and is never persisted to disk.
* **Local SQLite History & CSV Export**
  * Automatic persistence of every completed run (including link and ISP metadata) in local SQLite (`rusqlite` bundled).
  * Dedicated `HISTORY` view with engine filtering (`ALL` / `NDT7` / `LIBRESPEED`), dual-axis HiDPI **Trend Canvas** (Download, Upload, Max Bloat with hover inspection), entry deletion, and **Export / Copy CSV**.
* **Precision Instrument UI**
  * Matte, grid-aligned layout with `tabular-nums` readouts and two instant-sync themes: **OLED Dark** (`#000000`) and **White-Beige Light** (`#F5F2EB`).
  * 60–144 Hz HiDPI HTML5 Canvas plots driven by a `requestAnimationFrame` loop and mutable `useRef` buffer (zero React re-renders during active measurement).
* **Standalone CLI**
  * Built-in Rust CLI (`howfast-cli`) for headless terminal testing.

## Steadiness Grade Scale

| Grade | Latency Increase (`Loaded - Idle`) | Notes |
| :--- | :--- | :--- |
| **A+** | `< 5 ms` | Near-zero queueing delay under saturation |
| **A** | `5 – 29 ms` | Well-controlled queueing (e.g., active SQM) |
| **B** | `30 – 59 ms` | Noticeable load latency, usually acceptable |
| **C** | `60 – 149 ms` | Clear bufferbloat; interactive traffic may stutter |
| **D** | `150 – 399 ms` | Heavy buffer queueing under load |
| **F** | `>= 400 ms` | Severe bufferbloat or elevated packet/probe loss |

*Elevated probe loss (`>= 2%`) or TCP retransmissions (`>= 2%`) automatically apply grade penalties.*

## Architecture

```text
HowFaSt/
├── docs/                      # App icon master assets & README screenshots
├── src/                       # React + TypeScript + pure CSS + HiDPI Canvas
│   ├── components/            # ControlBar, NetworkStrip, MetricsStrip, TelemetryPlots, HistoryView, TrendCanvas, StatusFooter
│   ├── hooks/                 # useSpeedtest (useRef telemetry buffer), useHistory (SQLite bridge)
│   └── styles/                # tokens.css (OLED / Beige) + app.css
└── src-tauri/                 # Rust engine, SQLite storage & Tauri v2 bridge
    └── src/
        ├── lib.rs             # Tauri commands & event emitter
        ├── bin/cli.rs         # Standalone CLI runner (howfast-cli)
        ├── engine/            # ndt7.rs, librespeed.rs, bufferbloat.rs, grading.rs, netinfo.rs
        └── storage/           # db.rs (bundled SQLite + CSV export)
```

## Development & Build

### Prerequisites
* [Rust toolchain](https://rustup.rs/) (`cargo`, `rustc`)
* [Node.js](https://nodejs.org/) (LTS)
* Platform build tools required by [Tauri v2](https://v2.tauri.app/start/prerequisites/) (Windows: Visual Studio C++ Build Tools + WebView2)

### Run Desktop App (Dev)
```bash
npm install
npm run tauri dev
```

### Build Release Installer
```bash
npm run tauri build
```

### Run Standalone Engine CLI
```bash
cd src-tauri
cargo run --release --bin howfast-cli -- --engine ndt7 --duration 10
cargo run --release --bin howfast-cli -- --engine librespeed --duration 10 --streams 6
```

### Run Unit Tests
```bash
cd src-tauri
cargo test
```

## License

Released under the [MIT License](LICENSE).
