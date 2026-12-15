use crate::engine::bufferbloat::start_prober;
use crate::engine::grading::calculate_grade;
use crate::engine::{
    build_http_client, cancellable_sleep, generate_random_bytes, rolling_window_mbps, EngineError,
    EngineKind, EventSink, ServerInfo, SpeedtestConfig, TcpStats, TelemetryEvent, TestPhase,
    TestSummary,
};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;
use url::Url;

const LOCATE_URL: &str = "https://locate.measurementlab.net/v2/nearest/ndt/ndt7";
const NDT7_SUBPROTOCOL: &str = "net.measurementlab.ndt.v7";

#[derive(Debug, Deserialize)]
struct LocateResponse {
    #[serde(default)]
    results: Vec<LocateResult>,
}

#[derive(Debug, Deserialize)]
struct LocateResult {
    machine: String,
    #[serde(default)]
    location: Option<LocateLocation>,
    #[serde(default)]
    urls: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct LocateLocation {
    #[serde(default)]
    city: String,
    #[serde(default)]
    country: String,
}

#[derive(Debug, Deserialize, Default)]
struct Ndt7Measurement {
    #[serde(rename = "AppInfo", default)]
    app_info: Option<Ndt7AppInfo>,
    #[serde(rename = "TCPInfo", default)]
    tcp_info: Option<Ndt7TcpInfo>,
}

#[derive(Debug, Deserialize, Default)]
struct Ndt7AppInfo {
    #[serde(rename = "NumBytes", default)]
    num_bytes: Option<u64>,
}

#[derive(Debug, Deserialize, Default)]
struct Ndt7TcpInfo {
    #[serde(rename = "BytesSent", default)]
    bytes_sent: Option<u64>,
    #[serde(rename = "BytesRetrans", default)]
    bytes_retrans: Option<u64>,
    #[serde(rename = "BytesReceived", default)]
    bytes_received: Option<u64>,
    #[serde(rename = "MinRTT", default)]
    min_rtt: Option<u64>,
    #[serde(rename = "RTT", default)]
    rtt: Option<u64>,
}

pub async fn discover_ndt7_servers(client: &reqwest::Client) -> Result<Vec<ServerInfo>, EngineError> {
    let resp: LocateResponse = client
        .get(LOCATE_URL)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let mut servers = Vec::new();

    for res in resp.results {
        let dl = match res.urls.get("wss:///ndt/v7/download") {
            Some(u) => u.clone(),
            None => continue,
        };
        let ul = match res.urls.get("wss:///ndt/v7/upload") {
            Some(u) => u.clone(),
            None => continue,
        };

        let host = Url::parse(&dl)
            .ok()
            .and_then(|u| u.host_str().map(String::from))
            .unwrap_or_else(|| res.machine.clone());

        let location = res
            .location
            .map(|l| format!("{}, {}", l.city, l.country))
            .unwrap_or_else(|| "Unknown".to_string());

        let short_id = res.machine.split('.').next().unwrap_or(&res.machine);
        servers.push(ServerInfo {
            id: res.machine.clone(),
            name: format!("M-Lab {}", short_id),
            location,
            host: host.clone(),
            engine: EngineKind::Ndt7,
            ping_ms: None,
            dl_url: dl,
            ul_url: ul,
            ping_url: Some(format!("https://{}/", host)),
        });
    }

    if servers.is_empty() {
        return Err(EngineError::NoServer(
            "M-Lab Locate returned no NDT7 nodes".into(),
        ));
    }

    Ok(servers)
}

fn build_ws_request(
    ws_url: &str,
) -> Result<tokio_tungstenite::tungstenite::http::Request<()>, EngineError> {
    let mut req = ws_url.into_client_request()?;
    req.headers_mut().insert(
        "Sec-WebSocket-Protocol",
        HeaderValue::from_static(NDT7_SUBPROTOCOL),
    );
    Ok(req)
}

fn extract_tcp_stats(m: &Ndt7Measurement) -> Option<TcpStats> {
    let tcp = m.tcp_info.as_ref()?;
    let retrans_rate_pct = match (tcp.bytes_retrans, tcp.bytes_sent) {
        (Some(r), Some(s)) if s > 0 => Some((r as f64 / s as f64) * 100.0),
        _ => None,
    };
    Some(TcpStats {
        retrans_rate_pct,
        min_rtt_ms: tcp.min_rtt.map(|v| v as f64 / 1000.0),
        rtt_ms: tcp.rtt.map(|v| v as f64 / 1000.0),
        bytes_retrans: tcp.bytes_retrans,
        bytes_sent: tcp.bytes_sent,
    })
}

pub async fn run_ndt7_test(
    config: &SpeedtestConfig,
    tx: EventSink,
    cancel: Arc<AtomicBool>,
) -> Result<TestSummary, EngineError> {
    let test_start = Instant::now();
    let client = build_http_client(15)?;

    let _ = tx.send(TelemetryEvent::PhaseChanged {
        phase: TestPhase::Discovering,
        message: "Locating nearest M-Lab NDT7 node...".into(),
    });

    // Always request fresh Locate tokens (NDT7 access tokens expire after a few minutes)
    let fresh_servers = discover_ndt7_servers(&client).await?;
    if cancel.load(Ordering::Relaxed) {
        return Err(EngineError::Cancelled);
    }

    let server = if let Some(ref picked) = config.selected_server {
        fresh_servers
            .iter()
            .find(|s| s.id == picked.id)
            .cloned()
            .unwrap_or_else(|| fresh_servers[0].clone())
    } else {
        fresh_servers[0].clone()
    };

    let _ = tx.send(TelemetryEvent::ServerSelected(server.clone()));

    let mut probe_urls = Vec::new();
    if let Some(ref p) = server.ping_url {
        probe_urls.push(p.clone());
    }

    // Phase 1: Idle Latency
    let _ = tx.send(TelemetryEvent::PhaseChanged {
        phase: TestPhase::IdleLatency,
        message: "Measuring baseline idle latency...".into(),
    });
    let prober = start_prober(
        probe_urls,
        config.probe_interval_ms,
        test_start,
        tx.clone(),
        cancel.clone(),
    );
    if let Err(e) = cancellable_sleep(Duration::from_millis(2400), &cancel).await {
        prober.abort();
        return Err(e);
    }

    // Phase 2: Download
    prober.set_phase(TestPhase::Download);
    let _ = tx.send(TelemetryEvent::PhaseChanged {
        phase: TestPhase::Download,
        message: "Running NDT7 download...".into(),
    });
    let (download_mbps, latest_tcp) = match run_ndt7_download(
        &server.dl_url,
        Duration::from_secs(config.duration_secs),
        test_start,
        tx.clone(),
        cancel.clone(),
    )
    .await
    {
        Ok(res) => res,
        Err(e) => {
            prober.abort();
            return Err(e);
        }
    };

    if let Err(e) = cancellable_sleep(Duration::from_millis(350), &cancel).await {
        prober.abort();
        return Err(e);
    }

    // Phase 3: Upload
    prober.set_phase(TestPhase::Upload);
    let _ = tx.send(TelemetryEvent::PhaseChanged {
        phase: TestPhase::Upload,
        message: "Running NDT7 upload...".into(),
    });
    let upload_mbps = match run_ndt7_upload(
        &server.ul_url,
        Duration::from_secs(config.duration_secs),
        test_start,
        tx.clone(),
        cancel.clone(),
    )
    .await
    {
        Ok(v) => v,
        Err(e) => {
            prober.abort();
            return Err(e);
        }
    };

    let probe_report = prober.stop_and_collect().await;
    if cancel.load(Ordering::Relaxed) {
        return Err(EngineError::Cancelled);
    }

    let idle_ping_ms = probe_report
        .idle
        .median_ms
        .or_else(|| latest_tcp.as_ref().and_then(|t| t.min_rtt_ms))
        .unwrap_or(0.0);

    let dl_loaded = probe_report.download.median_ms;
    let ul_loaded = probe_report.upload.median_ms;
    let dl_bloat_ms = dl_loaded.map(|v| (v - idle_ping_ms).max(0.0)).unwrap_or(0.0);
    let ul_bloat_ms = ul_loaded.map(|v| (v - idle_ping_ms).max(0.0)).unwrap_or(0.0);
    let tcp_retrans_pct = latest_tcp.and_then(|t| t.retrans_rate_pct);

    let grade = calculate_grade(
        dl_bloat_ms,
        ul_bloat_ms,
        probe_report.overall_loss_pct,
        tcp_retrans_pct,
    );

    let summary = TestSummary {
        engine: EngineKind::Ndt7,
        server,
        download_mbps,
        upload_mbps,
        idle_ping_ms,
        idle_jitter_ms: probe_report.idle.jitter_ms,
        dl_loaded_ping_ms: dl_loaded,
        ul_loaded_ping_ms: ul_loaded,
        dl_bloat_ms,
        ul_bloat_ms,
        probe_loss_pct: probe_report.overall_loss_pct,
        tcp_retrans_pct,
        grade,
    };

    let _ = tx.send(TelemetryEvent::PhaseChanged {
        phase: TestPhase::Completed,
        message: "Test completed.".into(),
    });
    let _ = tx.send(TelemetryEvent::Completed(summary.clone()));

    Ok(summary)
}

async fn run_ndt7_download(
    ws_url: &str,
    duration: Duration,
    test_start: Instant,
    tx: EventSink,
    cancel: Arc<AtomicBool>,
) -> Result<(f64, Option<TcpStats>), EngineError> {
    let req = build_ws_request(ws_url)?;
    let (ws_stream, _) = connect_async(req).await?;
    let (_, mut read) = ws_stream.split();

    let phase_start = Instant::now();
    let deadline = phase_start + duration;
    let warmup_cutoff = Duration::from_millis(1500);

    let total_bytes = Arc::new(AtomicU64::new(0));
    let done = Arc::new(AtomicBool::new(false));
    let warmup_mark: Arc<Mutex<Option<(Instant, u64)>>> = Arc::new(Mutex::new(None));

    let sampler_bytes = total_bytes.clone();
    let sampler_done = done.clone();
    let sampler_cancel = cancel.clone();
    let sampler_warmup = warmup_mark.clone();
    let sampler_tx = tx.clone();

    let sampler = tokio::spawn(async move {
        let mut history = VecDeque::new();
        history.push_back((phase_start, 0u64));
        let mut tick = tokio::time::interval(Duration::from_millis(50));
        loop {
            tick.tick().await;
            if sampler_cancel.load(Ordering::Relaxed) {
                break;
            }
            let now = Instant::now();
            let bytes = sampler_bytes.load(Ordering::Relaxed);

            if now.duration_since(phase_start) >= warmup_cutoff {
                let mut guard = sampler_warmup.lock().unwrap();
                if guard.is_none() {
                    *guard = Some((now, bytes));
                }
            }

            let mbps = rolling_window_mbps(&mut history, now, bytes, Duration::from_millis(500));
            let _ = sampler_tx.send(TelemetryEvent::ThroughputSample {
                phase: TestPhase::Download,
                elapsed_ms: test_start.elapsed().as_millis() as u64,
                mbps,
                bytes_total: bytes,
            });

            if sampler_done.load(Ordering::Relaxed) || now >= deadline {
                break;
            }
        }
    });

    let mut latest_tcp: Option<TcpStats> = None;

    loop {
        if cancel.load(Ordering::Relaxed) {
            done.store(true, Ordering::Relaxed);
            let _ = sampler.await;
            return Err(EngineError::Cancelled);
        }
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        let step = (deadline - now).min(Duration::from_millis(150));

        match tokio::time::timeout(step, read.next()).await {
            Ok(Some(Ok(Message::Binary(bin)))) => {
                total_bytes.fetch_add(bin.len() as u64, Ordering::Relaxed);
            }
            Ok(Some(Ok(Message::Text(txt)))) => {
                total_bytes.fetch_add(txt.len() as u64, Ordering::Relaxed);
                if let Ok(measurement) = serde_json::from_str::<Ndt7Measurement>(txt.as_str()) {
                    if let Some(stats) = extract_tcp_stats(&measurement) {
                        let _ = tx.send(TelemetryEvent::TcpStats(stats.clone()));
                        latest_tcp = Some(stats);
                    }
                }
            }
            Ok(Some(Ok(Message::Close(_)))) | Ok(None) | Ok(Some(Err(_))) => break,
            Ok(Some(Ok(_))) | Err(_) => {}
        }
    }

    done.store(true, Ordering::Relaxed);
    let _ = sampler.await;

    let end_time = Instant::now();
    let end_bytes = total_bytes.load(Ordering::Relaxed);
    let (ref_t, ref_b) = warmup_mark.lock().unwrap().unwrap_or((phase_start, 0));

    let dt = end_time.duration_since(ref_t).as_secs_f64().max(0.05);
    let avg_mbps = ((end_bytes.saturating_sub(ref_b)) as f64 * 8.0) / dt / 1_000_000.0;

    Ok((avg_mbps, latest_tcp))
}

async fn run_ndt7_upload(
    ws_url: &str,
    duration: Duration,
    test_start: Instant,
    tx: EventSink,
    cancel: Arc<AtomicBool>,
) -> Result<f64, EngineError> {
    let req = build_ws_request(ws_url)?;
    let (ws_stream, _) = connect_async(req).await?;
    let (mut write, mut read) = ws_stream.split();

    let phase_start = Instant::now();
    let deadline = phase_start + duration;
    let warmup_cutoff = Duration::from_millis(1500);

    let client_bytes = Arc::new(AtomicU64::new(0));
    let server_bytes = Arc::new(AtomicU64::new(0));
    let done = Arc::new(AtomicBool::new(false));
    let warmup_mark: Arc<Mutex<Option<(Instant, u64)>>> = Arc::new(Mutex::new(None));

    let r_server_bytes = server_bytes.clone();
    let r_done = done.clone();
    let r_cancel = cancel.clone();
    let reader = tokio::spawn(async move {
        while !r_done.load(Ordering::Relaxed) && !r_cancel.load(Ordering::Relaxed) {
            match tokio::time::timeout(Duration::from_millis(200), read.next()).await {
                Ok(Some(Ok(Message::Text(txt)))) => {
                    if let Ok(m) = serde_json::from_str::<Ndt7Measurement>(txt.as_str()) {
                        let srv = m
                            .tcp_info
                            .and_then(|t| t.bytes_received)
                            .or_else(|| m.app_info.and_then(|a| a.num_bytes));
                        if let Some(b) = srv {
                            r_server_bytes.store(b, Ordering::Relaxed);
                        }
                    }
                }
                Ok(Some(Ok(Message::Close(_)))) | Ok(None) | Ok(Some(Err(_))) => break,
                _ => {}
            }
        }
    });

    let s_client_bytes = client_bytes.clone();
    let s_server_bytes = server_bytes.clone();
    let s_done = done.clone();
    let s_cancel = cancel.clone();
    let s_warmup = warmup_mark.clone();
    let s_tx = tx.clone();

    let sampler = tokio::spawn(async move {
        let mut history = VecDeque::new();
        history.push_back((phase_start, 0u64));
        let mut tick = tokio::time::interval(Duration::from_millis(50));
        loop {
            tick.tick().await;
            if s_cancel.load(Ordering::Relaxed) {
                break;
            }
            let now = Instant::now();
            let srv = s_server_bytes.load(Ordering::Relaxed);
            let bytes = if srv > 0 {
                srv
            } else {
                s_client_bytes.load(Ordering::Relaxed)
            };

            if now.duration_since(phase_start) >= warmup_cutoff {
                let mut guard = s_warmup.lock().unwrap();
                if guard.is_none() {
                    *guard = Some((now, bytes));
                }
            }

            let mbps = rolling_window_mbps(&mut history, now, bytes, Duration::from_millis(600));
            let _ = s_tx.send(TelemetryEvent::ThroughputSample {
                phase: TestPhase::Upload,
                elapsed_ms: test_start.elapsed().as_millis() as u64,
                mbps,
                bytes_total: bytes,
            });

            if s_done.load(Ordering::Relaxed) || now >= deadline {
                break;
            }
        }
    });

    let max_chunk: usize = 256 * 1024;
    let payload = generate_random_bytes(max_chunk);
    let mut msg_size: usize = 8 * 1024;

    while Instant::now() < deadline {
        if cancel.load(Ordering::Relaxed) {
            done.store(true, Ordering::Relaxed);
            let _ = sampler.await;
            let _ = reader.await;
            return Err(EngineError::Cancelled);
        }
        let frame = payload.slice(0..msg_size);
        let send_res = tokio::time::timeout(
            Duration::from_millis(1000),
            write.send(Message::Binary(frame)),
        )
        .await;

        match send_res {
            Ok(Ok(())) => {
                let sent =
                    client_bytes.fetch_add(msg_size as u64, Ordering::Relaxed) + msg_size as u64;
                if msg_size < max_chunk && sent > (msg_size as u64 * 16) {
                    msg_size = (msg_size * 2).min(max_chunk);
                }
            }
            _ => break,
        }
    }

    let _ = tokio::time::timeout(Duration::from_millis(350), write.close()).await;
    done.store(true, Ordering::Relaxed);
    let _ = sampler.await;
    let _ = reader.await;

    let end_time = Instant::now();
    let srv_final = server_bytes.load(Ordering::Relaxed);
    let end_bytes = if srv_final > 0 {
        srv_final
    } else {
        client_bytes.load(Ordering::Relaxed)
    };
    let (ref_t, ref_b) = warmup_mark.lock().unwrap().unwrap_or((phase_start, 0));

    let dt = end_time.duration_since(ref_t).as_secs_f64().max(0.05);
    let avg_mbps = ((end_bytes.saturating_sub(ref_b)) as f64 * 8.0) / dt / 1_000_000.0;

    Ok(avg_mbps)
}

