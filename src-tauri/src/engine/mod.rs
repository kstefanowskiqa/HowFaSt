pub mod bufferbloat;
pub mod grading;
pub mod librespeed;
pub mod ndt7;
pub mod netinfo;

use bytes::Bytes;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio::sync::mpsc::UnboundedSender;

pub use grading::SteadinessGrade;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EngineKind {
    Ndt7,
    LibreSpeed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TestPhase {
    Discovering,
    IdleLatency,
    Download,
    Upload,
    Completed,
    Aborted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    pub id: String,
    pub name: String,
    pub location: String,
    pub host: String,
    pub engine: EngineKind,
    pub ping_ms: Option<f64>,
    pub dl_url: String,
    pub ul_url: String,
    pub ping_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TcpStats {
    pub retrans_rate_pct: Option<f64>,
    pub min_rtt_ms: Option<f64>,
    pub rtt_ms: Option<f64>,
    pub bytes_retrans: Option<u64>,
    pub bytes_sent: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestSummary {
    pub engine: EngineKind,
    pub server: ServerInfo,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub idle_ping_ms: f64,
    pub idle_jitter_ms: f64,
    pub dl_loaded_ping_ms: Option<f64>,
    pub ul_loaded_ping_ms: Option<f64>,
    pub dl_bloat_ms: f64,
    pub ul_bloat_ms: f64,
    pub probe_loss_pct: f64,
    pub tcp_retrans_pct: Option<f64>,
    pub grade: SteadinessGrade,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "data",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TelemetryEvent {
    PhaseChanged {
        phase: TestPhase,
        message: String,
    },
    ServerSelected(ServerInfo),
    ThroughputSample {
        phase: TestPhase,
        elapsed_ms: u64,
        mbps: f64,
        bytes_total: u64,
    },
    LatencySample {
        phase: TestPhase,
        elapsed_ms: u64,
        rtt_ms: Option<f64>,
        timed_out: bool,
    },
    TcpStats(TcpStats),
    Completed(TestSummary),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedtestConfig {
    pub engine: EngineKind,
    pub duration_secs: u64,
    pub streams: usize,
    pub probe_interval_ms: u64,
    pub custom_server_url: Option<String>,
    pub selected_server: Option<ServerInfo>,
}

impl Default for SpeedtestConfig {
    fn default() -> Self {
        Self {
            engine: EngineKind::Ndt7,
            duration_secs: 10,
            streams: 6,
            probe_interval_ms: 100,
            custom_server_url: None,
            selected_server: None,
        }
    }
}

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("WebSocket error: {0}")]
    WebSocket(#[from] tokio_tungstenite::tungstenite::Error),
    #[error("URL parse error: {0}")]
    Url(#[from] url::ParseError),
    #[error("No available speedtest server found: {0}")]
    NoServer(String),
    #[error("Test cancelled by user")]
    Cancelled,
    #[error("Engine execution failed: {0}")]
    Runtime(String),
}

pub type EventSink = UnboundedSender<TelemetryEvent>;

pub async fn discover_servers(engine: EngineKind) -> Result<Vec<ServerInfo>, EngineError> {
    let client = build_http_client(12)?;
    match engine {
        EngineKind::Ndt7 => ndt7::discover_ndt7_servers(&client).await,
        EngineKind::LibreSpeed => librespeed::discover_ranked_servers(&client).await,
    }
}

pub async fn run_test(
    config: SpeedtestConfig,
    tx: EventSink,
    cancel: Arc<AtomicBool>,
) -> Result<TestSummary, EngineError> {
    match config.engine {
        EngineKind::Ndt7 => ndt7::run_ndt7_test(&config, tx, cancel).await,
        EngineKind::LibreSpeed => librespeed::run_librespeed_test(&config, tx, cancel).await,
    }
}

pub async fn cancellable_sleep(total: Duration, cancel: &Arc<AtomicBool>) -> Result<(), EngineError> {
    let deadline = Instant::now() + total;
    while Instant::now() < deadline {
        if cancel.load(Ordering::Relaxed) {
            return Err(EngineError::Cancelled);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        tokio::time::sleep(left.min(Duration::from_millis(80))).await;
    }
    Ok(())
}

/// Generates incompressible pseudo-random bytes using xorshift64.
pub fn generate_random_bytes(size: usize) -> Bytes {
    let mut buf = Vec::with_capacity(size);
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    while buf.len() < size {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let chunk = state.to_le_bytes();
        let remaining = size - buf.len();
        buf.extend_from_slice(&chunk[..remaining.min(8)]);
    }
    Bytes::from(buf)
}

/// Computes instantaneous throughput in Mbps over a rolling time window.
pub fn rolling_window_mbps(
    history: &mut VecDeque<(Instant, u64)>,
    now: Instant,
    total_bytes: u64,
    window: Duration,
) -> f64 {
    history.push_back((now, total_bytes));
    while history.len() > 2 {
        if let Some((oldest_t, _)) = history.front() {
            if now.duration_since(*oldest_t) > window {
                history.pop_front();
                continue;
            }
        }
        break;
    }
    if let Some((first_t, first_b)) = history.front() {
        let dt = now.duration_since(*first_t).as_secs_f64();
        if dt > 0.01 && total_bytes >= *first_b {
            return ((total_bytes - *first_b) as f64 * 8.0) / dt / 1_000_000.0;
        }
    }
    0.0
}

pub fn build_http_client(timeout_secs: u64) -> Result<reqwest::Client, EngineError> {
    Ok(reqwest::Client::builder()
        .user_agent("HowFaSt/0.2.0")
        .timeout(Duration::from_secs(timeout_secs))
        .build()?)
}


