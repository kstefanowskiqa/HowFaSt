# HowFaSt

**How Fast and Steady** — a lightweight desktop network speed and stability diagnostic tool built with **Tauri v2**, a native **Rust** telemetry engine, and a zero-rerender **HTML5 Canvas** oscilloscope UI.

Instead of measuring peak bandwidth alone, HowFaSt measures how your connection behaves under full saturation: **Bufferbloat** (Idle vs. Loaded Download/Upload RTT), **Jitter**, **Probe Loss**, and **TCP Retransmissions**.

## Features (`v0.1.0`)

* **Dual Measurement Engines**
  * **M-Lab NDT7** — Single-stream WebSocket/TLS test via M-Lab Locate v2 with server-reported `TCPInfo` (real TCP retransmission rate and `MinRTT`).
  * **LibreSpeed** — Multi-stream HTTP test (4 / 6 / 8 parallel streams) with automatic node probing, ranking, and manual server selection.
* **Bufferbloat & Steadiness Grading (`A+` to `F`)**
  * Parallel HTTP Keep-Alive RTT prober (10 Hz) running across Idle, Download, and Upload phases.
  * Computes median latency delta (`Loaded - Idle`), jitter, probe timeout rate, and a composite Steadiness Grade.
* **Precision Instrument UI**
  * Matte, grid-aligned layout with `tabular-nums` readouts and two switchable themes: **OLED Dark** (`#000000`) and **White-Beige Light** (`#F5F2EB`).
  * 60–144 Hz HiDPI HTML5 Canvas plots driven by a `requestAnimationFrame` loop and mutable telemetry buffer (zero React re-renders during active measurement).
* **Report Export & Standalone CLI**
  * One-click **Copy Text** / **Copy JSON** report export from the status bar.
  * Built-in Rust CLI (`howfast-cli`) for headless verification in the terminal.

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
├── src/                       # React + TypeScript + pure CSS + HiDPI Canvas
│   ├── components/            # ControlBar, MetricsStrip, TelemetryPlots, StatusFooter
│   ├── hooks/                 # useSpeedtest (Tauri events -> useRef telemetry buffer)
│   └── styles/                # tokens.css (OLED / Beige) + app.css
└── src-tauri/                 # Rust engine + Tauri v2 bridge
    └── src/
        ├── lib.rs             # Tauri commands & event emitter
        ├── bin/cli.rs         # Standalone CLI runner (howfast-cli)
        └── engine/            # ndt7.rs, librespeed.rs, bufferbloat.rs, grading.rs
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
