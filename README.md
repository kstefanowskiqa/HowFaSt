<div align="center">

<img src="docs/icon-master.png" width="76" height="76" alt="HowFaSt Icon" />

# HowFaSt

**How Fast and Steady** — a native desktop network throughput and stability diagnostic instrument built with **Rust**, **Tauri v2**, bundled **SQLite**, and a zero-rerender **HTML5 Canvas** oscilloscope UI.

[![CI](https://img.shields.io/github/actions/workflow/status/kstefanowskiqa/HowFaSt/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/kstefanowskiqa/HowFaSt/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/kstefanowskiqa/HowFaSt?style=flat-square&color=5B9BD5)](https://github.com/kstefanowskiqa/HowFaSt/releases/latest)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64-1E2127?style=flat-square)](https://github.com/kstefanowskiqa/HowFaSt/releases/latest)
[![Stack](https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri%20v2-D49B54?style=flat-square)](#architecture)
[![License](https://img.shields.io/github/license/kstefanowskiqa/HowFaSt?style=flat-square&color=5EA67A)](LICENSE)

[Download](#download) · [Screenshots](#screenshots) · [Engines](#measurement-engines) · [Methodology](#measurement-methodology) · [Privacy](#privacy--network-endpoints) · [Build & CLI](#development--cli) · [Roadmap](#roadmap)

</div>

---

Peak bandwidth tells only half the story. A gigabit connection with severe queueing delay under load still stutters during calls, remote sessions, and gaming. **HowFaSt** measures both speed and responsiveness simultaneously — tracking **Bufferbloat** (Idle vs. Loaded Download/Upload RTT), **Jitter**, **Probe Loss**, and **TCP Retransmissions** inside a lightweight (~2–3 MB) native package.

### Engineering Highlights

* **Zero-Rerender Telemetry Pipeline:** Rust streams samples at 20 Hz into a mutable `useRef` buffer; HiDPI HTML5 Canvas plots and `tabular-nums` counters render in a dedicated 60–144 Hz `requestAnimationFrame` loop with zero React re-renders during active tests.
* **Precision Instrument Aesthetic:** Matte, grid-aligned layout with zero gradients, glow effects, or decorative clutter — available in **OLED Dark** (`#000000`) and **White-Beige Light** (`#F5F2EB`).
* **Local-First History & Context:** Every completed test is stored automatically in a local bundled **SQLite** database alongside active NIC type, link speed, DNS lookup latency, and ISP/ASN metadata, with one-click **CSV / Text / JSON** export.
* **Privacy by Default:** Public IP is masked (`•••.•••.•••.•••`) in the UI, redacted in copied reports unless explicitly revealed via `SHOW IP`, and never written to SQLite or CSV exports.

---

## Download

Grab the latest Windows x64 installer from **[GitHub Releases](https://github.com/kstefanowskiqa/HowFaSt/releases/latest)**:

* **`howfast_x.y.z_x64-setup.exe`** — NSIS installer *(recommended)*
* **`howfast_x.y.z_x64_en-US.msi`** — Windows MSI package

> [!NOTE]
> * Requires Microsoft Edge WebView2 Runtime (pre-installed on Windows 11 and most Windows 10 systems).
> * Release binaries are currently unsigned, so Windows SmartScreen may prompt for confirmation on first launch. SHA-256 checksums are published with each release.

---

## Screenshots

<table>
  <tr>
    <td width="50%" align="center">
      <strong>LIVE — OLED Dark</strong><br /><br />
      <img src="docs/screenshot-oled.png" alt="HowFaSt LIVE view in OLED Dark theme" />
    </td>
    <td width="50%" align="center">
      <strong>LIVE — White-Beige Light</strong><br /><br />
      <img src="docs/screenshot-beige.png" alt="HowFaSt LIVE view in White-Beige Light theme" />
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <strong>HISTORY — Local SQLite Log & Dual-Axis Trend Plot</strong><br /><br />
      <img src="docs/screenshot-history.png" alt="HowFaSt HISTORY view with SQLite table and HiDPI trend canvas" />
    </td>
  </tr>
</table>

---

## Measurement Engines

HowFaSt ships with two independent native Rust engines selectable directly from the top control bar:

| Capability | **M-Lab NDT7** | **LibreSpeed** |
| :--- | :--- | :--- |
| **Transport** | Single-stream WebSocket / TLS | Multi-stream HTTP (4 / 6 / 8 parallel streams) |
| **Server Discovery** | M-Lab Locate API v2 (nearest nodes) | Public LibreSpeed directory with parallel latency ranking |
| **Custom LAN Target** | — | Supported (`CUSTOM URL...` for self-hosted instances) |
| **Loss / Reliability Metric** | Server-side `TCPInfo` Retransmission Rate + Probe Loss | 10 Hz HTTP Keep-Alive Probe Loss / Timeout Rate |
| **Best Used For** | Single-flow TCP saturation & transport-layer diagnostics | Peak multi-stream bandwidth & local LAN/Wi-Fi testing |

---

## Measurement Methodology

1. **Baseline Idle Phase (2.4 s):** A dedicated HTTP Keep-Alive prober warms up the TLS socket and samples baseline RTT every `100 ms` (10 Hz) to establish median Idle Ping and RFC-style Jitter.
2. **Saturated Download & Upload Phases (8 / 10 / 15 s each):**
   * Incompressible pseudo-random payloads (`xorshift64`) prevent transparent link compression from skewing results.
   * The first **1.5 s** of each phase is excluded from the final average to avoid TCP slow-start bias.
   * Live curves use a 500–600 ms rolling window sampled every `50 ms` (20 Hz).
3. **Loaded Latency & Steadiness Grading:** The prober remains active throughout Download and Upload. Bufferbloat delta is calculated as `max(0, median_loaded_rtt - median_idle_rtt)` for each direction, and the worst delta determines the base grade:

| Grade | Latency Increase (`Loaded - Idle`) | Interpretation |
| :---: | :--- | :--- |
| **A+** | `< 5 ms` | Near-zero queueing delay under full saturation |
| **A** | `5 – 29 ms` | Well-controlled queueing (e.g., active SQM / CAKE) |
| **B** | `30 – 59 ms` | Noticeable load latency; generally acceptable for interactive traffic |
| **C** | `60 – 149 ms` | Clear bufferbloat; calls and games may stutter under load |
| **D** | `150 – 399 ms` | Heavy buffer queueing under load |
| **F** | `>= 400 ms` | Severe bufferbloat or elevated packet/probe loss |

*Additional penalties apply automatically when probe timeout loss reaches `>= 2%` (or `>= 5%` / `>= 15%`) or when NDT7 `TCPInfo` retransmissions reach `>= 2%` / `>= 5%`.*

---

## Privacy & Network Endpoints

HowFaSt contains no analytics, crash telemetry, or background tracking. Network requests are issued strictly to perform diagnostics:

| Endpoint | Purpose |
| :--- | :--- |
| `locate.measurementlab.net` | Discover nearest M-Lab NDT7 nodes & measure system DNS lookup time |
| `librespeed.org` | Fetch public LibreSpeed server directory |
| `speed.cloudflare.com/meta` *(fallback: `ipinfo.io/json`)* | Resolve ISP, ASN, approximate city/country, and public IP for `NetworkStrip` |
| `cp.cloudflare.com/generate_204` | Fallback HTTP Keep-Alive RTT probe target if a speedtest host blocks probes |

* **Local Storage:** History is saved locally in `%APPDATA%\dev.howfast.client\howfast_history.db` (SQLite WAL mode).
* **No IP Persistence:** Your public IP is held only in memory for optional display (`SHOW IP`) and is never written to SQLite or exported CSV files.

---

## Development & CLI

<details>
<summary><strong>Project Architecture</strong></summary>

```text
HowFaSt/
├── .github/workflows/ci.yml   # Automated tsc, Vite build, and Rust unit tests
├── docs/                      # Master icon assets & README screenshots
├── src/                       # React + TypeScript + pure CSS + HiDPI Canvas
│   ├── components/            # ControlBar, NetworkStrip, MetricsStrip, TelemetryPlots, HistoryView, TrendCanvas, StatusFooter
│   ├── hooks/                 # useSpeedtest (useRef telemetry buffer), useHistory (SQLite bridge)
│   ├── styles/                # tokens.css (OLED / Beige) + app.css
│   └── types/                 # telemetry.ts (mirrors Rust serde payloads)
└── src-tauri/                 # Native Rust engine, SQLite storage & Tauri v2 bridge
    └── src/
        ├── lib.rs             # Tauri commands & event emitter
        ├── bin/cli.rs         # Standalone CLI runner (howfast-cli)
        ├── engine/            # ndt7.rs, librespeed.rs, bufferbloat.rs, grading.rs, netinfo.rs
        └── storage/           # db.rs (bundled SQLite + CSV export)
```

</details>

<details>
<summary><strong>Build from Source</strong></summary>

**Prerequisites:** [Rust toolchain](https://rustup.rs/), [Node.js LTS](https://nodejs.org/), and [Tauri v2 platform prerequisites](https://v2.tauri.app/start/prerequisites/) (Windows: Visual Studio C++ Build Tools + WebView2).

```bash
# Install frontend dependencies
npm install

# Run desktop app in development mode
npm run tauri dev

# Build optimized release installers (.exe NSIS + .msi)
npm run tauri build

# Run Rust unit tests & TypeScript typecheck
cd src-tauri && cargo test
cd .. && npx tsc --noEmit
```

</details>

<details>
<summary><strong>Standalone CLI Runner (<code>howfast-cli</code>)</strong></summary>

The measurement engine is decoupled from Tauri and can be executed directly from the terminal:

```bash
cd src-tauri

# Run M-Lab NDT7 test (10s per phase)
cargo run --release --bin howfast-cli -- --engine ndt7 --duration 10

# Run LibreSpeed multi-stream test (6 streams)
cargo run --release --bin howfast-cli -- --engine librespeed --duration 10 --streams 6

# Test a self-hosted LibreSpeed server on your LAN
cargo run --release --bin howfast-cli -- --engine librespeed --url http://192.168.1.10:8080 --duration 8 --streams 6
```

</details>

---

## Roadmap

Planned milestones for **`v0.3.0`** (full engineering history is maintained in [`DEVLOG.md`](DEVLOG.md)):

- [ ] Instrument keyboard shortcuts & automated GitHub Release workflow
- [ ] Measurement notes/tags and expandable run inspector in `HISTORY`
- [ ] Offscreen PNG report card export (`SAVE PNG` / `COPY PNG`) in active theme
- [ ] Built-in LAN server mode (`howfast-cli --serve`) for local Wi-Fi/Ethernet benchmarking
- [ ] Optional `iperf3` adapter for LAN TCP and UDP (jitter & packet loss) tests
- [ ] System Tray minimization and background scheduled monitoring

---

## License

Released under the [MIT License](LICENSE).
