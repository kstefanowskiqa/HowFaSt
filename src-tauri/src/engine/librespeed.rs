use crate::engine::bufferbloat::start_prober;
use crate::engine::grading::calculate_grade;
use crate::engine::{
    build_http_client, cancellable_sleep, generate_random_bytes, rolling_window_mbps, EngineError,
    EngineKind, EventSink, ServerInfo, SpeedtestConfig, TelemetryEvent, TestPhase, TestSummary,
};
use bytes::Bytes;
use futures_util::StreamExt;
use serde::Deserialize;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use url::Url;

const LIBRESPEED_SERVERS_URL: &str = "https://librespeed.org/backend-servers/servers.php";

#[derive(Debug, Deserialize)]
struct RawLibreServer {
    #[serde(default)]
    id: serde_json::Value,
    name: String,
    server: String,
    #[serde(rename = "dlURL", default)]
    dl_url: String,
    #[serde(rename = "ulURL", default)]
    ul_url: String,
    #[serde(rename = "pingURL", default)]
    ping_url: String,
}

fn normalize_base_url(raw: &str) -> String {
    let trimmed = raw.trim();
    let with_scheme = if trimmed.starts_with("//") {
        format!("https:{}", trimmed)
    } else if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        format!("https://{}", trimmed)
    } else {
        trimmed.to_string()
    };
    if with_scheme.ends_with('/') {
        with_scheme
    } else {
        format!("{}/", with_scheme)
    }
}

fn join_endpoint(base: &str, path: &str, fallback: &str) -> String {
    let p = if path.trim().is_empty() {
        fallback
    } else {
        path.trim()
    };
    if p.starts_with("http://") || p.starts_with("https://") {
        p.to_string()
    } else if p.starts_with("//") {
        format!("https:{}", p)
    } else {
        format!("{}{}", base, p.trim_start_matches('/'))
    }
}

pub async fn fetch_librespeed_servers(
    client: &reqwest::Client,
) -> Result<Vec<ServerInfo>, EngineError> {
    let raw: Vec<RawLibreServer> = client
        .get(LIBRESPEED_SERVERS_URL)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let mut out = Vec::new();
    for s in raw {
        let base = normalize_base_url(&s.server);
        if !base.starts_with("https://") {
            continue;
        }
        let host = Url::parse(&base)
            .ok()
            .and_then(|u| u.host_str().map(String::from))
            .unwrap_or_else(|| base.clone());

        let dl_url = join_endpoint(&base, &s.dl_url, "garbage.php");
        let ul_url = join_endpoint(&base, &s.ul_url, "empty.php");
        let ping_url = join_endpoint(&base, &s.ping_url, "empty.php");

        out.push(ServerInfo {
            id: s.id.to_string().trim_matches('"').to_string(),
            name: s.name,
            location: host.clone(),
            host,
            engine: EngineKind::LibreSpeed,
            ping_ms: None,
            dl_url,
            ul_url,
            ping_url: Some(ping_url),
        });
    }

    if out.is_empty() {
        return Err(EngineError::NoServer(
            "LibreSpeed directory returned no usable HTTPS servers".into(),
        ));
    }
    Ok(out)
}

fn build_custom_server(url: &str) -> ServerInfo {
    let base = normalize_base_url(url);
    let host = Url::parse(&base)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_else(|| base.clone());
    ServerInfo {
        id: "custom".into(),
        name: format!("Custom ({})", host),
        location: host.clone(),
        host,
        engine: EngineKind::LibreSpeed,
        ping_ms: None,
        dl_url: join_endpoint(&base, "garbage.php", "garbage.php"),
        ul_url: join_endpoint(&base, "empty.php", "empty.php"),
        ping_url: Some(join_endpoint(&base, "empty.php", "empty.php")),
    }
}

pub async fn discover_ranked_servers(
    client: &reqwest::Client,
) -> Result<Vec<ServerInfo>, EngineError> {
    let servers = fetch_librespeed_servers(client).await?;
    let priority_keywords = [
        "poland", "warsaw", "gdansk", "krakow", "poznan", "germany", "frankfurt",
        "berlin", "czech", "prague", "netherlands", "amsterdam", "austria", "vienna",
    ];

    let mut candidates: Vec<ServerInfo> = servers
        .iter()
        .filter(|s| {
            let lower = s.name.to_lowercase();
            priority_keywords.iter().any(|k| lower.contains(k))
        })
        .take(12)
        .cloned()
        .collect();

    for s in &servers {
        if candidates.len() >= 16 {
            break;
        }
        if !candidates.iter().any(|c| c.id == s.id) {
            candidates.push(s.clone());
        }
    }

    let probe_client = reqwest::Client::builder()
        .user_agent("HowFaSt-Select/0.2.0")
        .timeout(Duration::from_millis(2000))
        .build()?;

    let mut handles = Vec::new();
    for mut server in candidates {
        let c = probe_client.clone();
        handles.push(tokio::spawn(async move {
            let ping_url = server
                .ping_url
                .clone()
                .unwrap_or_else(|| server.ul_url.clone());
            if c.get(&ping_url).send().await.is_err() {
                return None;
            }
            let mut best = f64::MAX;
            for i in 0..2 {
                let t0 = Instant::now();
                let u = format!("{}?r={}", ping_url, i);
                if let Ok(resp) = c.get(&u).send().await {
                    if resp.status().is_success() {
                        let _ = resp.bytes().await;
                        best = best.min(t0.elapsed().as_secs_f64() * 1000.0);
                    }
                }
            }
            if best < f64::MAX {
                server.ping_ms = Some((best * 10.0).round() / 10.0);
                Some(server)
            } else {
                None
            }
        }));
    }

    let mut live: Vec<ServerInfo> = Vec::new();
    for h in handles {
        if let Ok(Some(s)) = h.await {
            live.push(s);
        }
    }

    live.sort_by(|a, b| {
        a.ping_ms
            .unwrap_or(f64::MAX)
            .total_cmp(&b.ping_ms.unwrap_or(f64::MAX))
    });

    if live.is_empty() {
        return Err(EngineError::NoServer(
            "No LibreSpeed server responded to probe".into(),
        ));
    }

    Ok(live)
}

pub async fn run_librespeed_test(
    config: &SpeedtestConfig,
    tx: EventSink,
    cancel: Arc<AtomicBool>,
) -> Result<TestSummary, EngineError> {
    let test_start = Instant::now();
    let client = build_http_client(15)?;

    let _ = tx.send(TelemetryEvent::PhaseChanged {
        phase: TestPhase::Discovering,
        message: "Selecting lowest-latency LibreSpeed node...".into(),
    });

    let server = if let Some(ref custom) = config.custom_server_url {
        build_custom_server(custom)
    } else if let Some(ref picked) = config.selected_server {
        picked.clone()
    } else {
        let ranked = discover_ranked_servers(&client).await?;
        ranked[0].clone()
    };

    if cancel.load(Ordering::Relaxed) {
        return Err(EngineError::Cancelled);
    }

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

    // Phase 2: Multi-stream Download
    let dl_streams = config.streams.clamp(1, 12);
    prober.set_phase(TestPhase::Download);
    let _ = tx.send(TelemetryEvent::PhaseChanged {
        phase: TestPhase::Download,
        message: format!("Running multi-stream download ({} streams)...", dl_streams),
    });
    let download_mbps = match run_multi_download(
        &server.dl_url,
        dl_streams,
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

    if let Err(e) = cancellable_sleep(Duration::from_millis(350), &cancel).await {
        prober.abort();
        return Err(e);
    }

    // Phase 3: Multi-stream Upload (4 MiB payloads, up to 8 streams)
    let ul_streams = config.streams.clamp(1, 8);
    prober.set_phase(TestPhase::Upload);
    let _ = tx.send(TelemetryEvent::PhaseChanged {
        phase: TestPhase::Upload,
        message: format!("Running multi-stream upload ({} streams)...", ul_streams),
    });
    let upload_mbps = match run_multi_upload(
        &server.ul_url,
        ul_streams,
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
        .or(server.ping_ms)
        .unwrap_or(0.0);

    let dl_loaded = probe_report.download.median_ms;
    let ul_loaded = probe_report.upload.median_ms;
    let dl_bloat_ms = dl_loaded.map(|v| (v - idle_ping_ms).max(0.0)).unwrap_or(0.0);
    let ul_bloat_ms = ul_loaded.map(|v| (v - idle_ping_ms).max(0.0)).unwrap_or(0.0);

    let grade = calculate_grade(dl_bloat_ms, ul_bloat_ms, probe_report.overall_loss_pct, None);

    let summary = TestSummary {
        engine: EngineKind::LibreSpeed,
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
        tcp_retrans_pct: None,
        grade,
    };

    let _ = tx.send(TelemetryEvent::PhaseChanged {
        phase: TestPhase::Completed,
        message: "Test completed.".into(),
    });
    let _ = tx.send(TelemetryEvent::Completed(summary.clone()));

    Ok(summary)
}

async fn run_multi_download(
    dl_url: &str,
    streams: usize,
    duration: Duration,
    test_start: Instant,
    tx: EventSink,
    cancel: Arc<AtomicBool>,
) -> Result<f64, EngineError> {
    let client = reqwest::Client::builder()
        .user_agent("HowFaSt-DL/0.2.0")
        .timeout(Duration::from_secs(duration.as_secs() + 5))
        .build()?;

    let phase_start = Instant::now();
    let deadline = phase_start + duration;
    let warmup_cutoff = Duration::from_millis(1500);

    let total_bytes = Arc::new(AtomicU64::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let warmup_mark: Arc<Mutex<Option<(Instant, u64)>>> = Arc::new(Mutex::new(None));

    let mut workers = Vec::with_capacity(streams);
    for worker_id in 0..streams {
        let c = client.clone();
        let url = dl_url.to_string();
        let counter = total_bytes.clone();
        let stop_flag = stop.clone();
        let cancel_flag = cancel.clone();

        workers.push(tokio::spawn(async move {
            let mut req_seq: u64 = 0;
            while !stop_flag.load(Ordering::Relaxed) && !cancel_flag.load(Ordering::Relaxed) {
                req_seq += 1;
                let sep = if url.contains('?') { '&' } else { '?' };
                let target = format!("{}{}ckSize=100&r={}_{}", url, sep, worker_id, req_seq);

                let resp = match c.get(&target).send().await {
                    Ok(r) if r.status().is_success() => r,
                    _ => {
                        tokio::time::sleep(Duration::from_millis(150)).await;
                        continue;
                    }
                };

                let mut stream = resp.bytes_stream();
                while let Some(chunk_res) = stream.next().await {
                    if stop_flag.load(Ordering::Relaxed) || cancel_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    match chunk_res {
                        Ok(chunk) => {
                            counter.fetch_add(chunk.len() as u64, Ordering::Relaxed);
                        }
                        Err(_) => break,
                    }
                }
            }
        }));
    }

    let mut history = VecDeque::new();
    history.push_back((phase_start, 0u64));
    let mut tick = tokio::time::interval(Duration::from_millis(50));

    while Instant::now() < deadline {
        tick.tick().await;
        if cancel.load(Ordering::Relaxed) {
            stop.store(true, Ordering::Relaxed);
            for w in workers {
                w.abort();
            }
            return Err(EngineError::Cancelled);
        }
        let now = Instant::now();
        let bytes = total_bytes.load(Ordering::Relaxed);

        if now.duration_since(phase_start) >= warmup_cutoff {
            let mut guard = warmup_mark.lock().unwrap();
            if guard.is_none() {
                *guard = Some((now, bytes));
            }
        }

        let mbps = rolling_window_mbps(&mut history, now, bytes, Duration::from_millis(500));
        let _ = tx.send(TelemetryEvent::ThroughputSample {
            phase: TestPhase::Download,
            elapsed_ms: test_start.elapsed().as_millis() as u64,
            mbps,
            bytes_total: bytes,
        });
    }

    stop.store(true, Ordering::Relaxed);
    let end_time = Instant::now();
    let end_bytes = total_bytes.load(Ordering::Relaxed);

    for w in workers {
        w.abort();
    }

    let (ref_t, ref_b) = warmup_mark.lock().unwrap().unwrap_or((phase_start, 0));
    let dt = end_time.duration_since(ref_t).as_secs_f64().max(0.05);
    Ok(((end_bytes.saturating_sub(ref_b)) as f64 * 8.0) / dt / 1_000_000.0)
}

async fn run_multi_upload(
    ul_url: &str,
    streams: usize,
    duration: Duration,
    test_start: Instant,
    tx: EventSink,
    cancel: Arc<AtomicBool>,
) -> Result<f64, EngineError> {
    let client = reqwest::Client::builder()
        .user_agent("HowFaSt-UL/0.2.0")
        .timeout(Duration::from_secs(duration.as_secs() + 5))
        .build()?;

    let phase_start = Instant::now();
    let deadline = phase_start + duration;
    let warmup_cutoff = Duration::from_millis(1500);

    let total_bytes = Arc::new(AtomicU64::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let warmup_mark: Arc<Mutex<Option<(Instant, u64)>>> = Arc::new(Mutex::new(None));

    let chunk_size: usize = 64 * 1024;
    let post_size: usize = 4 * 1024 * 1024;
    let chunk_data = generate_random_bytes(chunk_size);

    let mut workers = Vec::with_capacity(streams);
    for worker_id in 0..streams {
        let c = client.clone();
        let url = ul_url.to_string();
        let counter = total_bytes.clone();
        let stop_flag = stop.clone();
        let cancel_flag = cancel.clone();
        let chunk = chunk_data.clone();

        workers.push(tokio::spawn(async move {
            let mut req_seq: u64 = 0;
            while !stop_flag.load(Ordering::Relaxed) && !cancel_flag.load(Ordering::Relaxed) {
                req_seq += 1;
                let sep = if url.contains('?') { '&' } else { '?' };
                let target = format!("{}{}r={}_{}", url, sep, worker_id, req_seq);

                let body_stream = futures_util::stream::unfold(
                    (
                        0usize,
                        chunk.clone(),
                        counter.clone(),
                        stop_flag.clone(),
                        cancel_flag.clone(),
                    ),
                    move |(sent, ch, cnt, stp, cnl)| async move {
                        if sent >= post_size
                            || stp.load(Ordering::Relaxed)
                            || cnl.load(Ordering::Relaxed)
                        {
                            return None;
                        }
                        let len = ch.len();
                        cnt.fetch_add(len as u64, Ordering::Relaxed);
                        Some((
                            Ok::<Bytes, std::io::Error>(ch.clone()),
                            (sent + len, ch, cnt, stp, cnl),
                        ))
                    },
                );

                let _ = c
                    .post(&target)
                    .header("Content-Type", "application/octet-stream")
                    .body(reqwest::Body::wrap_stream(body_stream))
                    .send()
                    .await;
            }
        }));
    }

    let mut history = VecDeque::new();
    history.push_back((phase_start, 0u64));
    let mut tick = tokio::time::interval(Duration::from_millis(50));

    while Instant::now() < deadline {
        tick.tick().await;
        if cancel.load(Ordering::Relaxed) {
            stop.store(true, Ordering::Relaxed);
            for w in workers {
                w.abort();
            }
            return Err(EngineError::Cancelled);
        }
        let now = Instant::now();
        let bytes = total_bytes.load(Ordering::Relaxed);

        if now.duration_since(phase_start) >= warmup_cutoff {
            let mut guard = warmup_mark.lock().unwrap();
            if guard.is_none() {
                *guard = Some((now, bytes));
            }
        }

        let mbps = rolling_window_mbps(&mut history, now, bytes, Duration::from_millis(600));
        let _ = tx.send(TelemetryEvent::ThroughputSample {
            phase: TestPhase::Upload,
            elapsed_ms: test_start.elapsed().as_millis() as u64,
            mbps,
            bytes_total: bytes,
        });
    }

    stop.store(true, Ordering::Relaxed);
    let end_time = Instant::now();
    let end_bytes = total_bytes.load(Ordering::Relaxed);

    for w in workers {
        w.abort();
    }

    let (ref_t, ref_b) = warmup_mark.lock().unwrap().unwrap_or((phase_start, 0));
    let dt = end_time.duration_since(ref_t).as_secs_f64().max(0.05);
    Ok(((end_bytes.saturating_sub(ref_b)) as f64 * 8.0) / dt / 1_000_000.0)
}


