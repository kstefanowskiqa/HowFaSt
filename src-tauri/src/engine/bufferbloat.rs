use crate::engine::grading::{compute_latency_stats, LatencyStats};
use crate::engine::{EventSink, TelemetryEvent, TestPhase};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::watch;
use tokio::task::JoinHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProbeState {
    Phase(TestPhase),
    Stop,
}

#[derive(Debug, Clone)]
pub struct ProbeReport {
    pub idle: LatencyStats,
    pub download: LatencyStats,
    pub upload: LatencyStats,
    pub overall_loss_pct: f64,
}

pub struct ProbeHandle {
    state_tx: watch::Sender<ProbeState>,
    join_handle: JoinHandle<ProbeReport>,
}

impl ProbeHandle {
    pub fn set_phase(&self, phase: TestPhase) {
        let _ = self.state_tx.send(ProbeState::Phase(phase));
    }

    pub fn abort(self) {
        let _ = self.state_tx.send(ProbeState::Stop);
        self.join_handle.abort();
    }

    pub async fn stop_and_collect(self) -> ProbeReport {
        let _ = self.state_tx.send(ProbeState::Stop);
        self.join_handle.await.unwrap_or_else(|_| ProbeReport {
            idle: LatencyStats::default(),
            download: LatencyStats::default(),
            upload: LatencyStats::default(),
            overall_loss_pct: 0.0,
        })
    }
}

pub fn start_prober(
    candidate_urls: Vec<String>,
    interval_ms: u64,
    start_instant: Instant,
    tx: EventSink,
    cancel: Arc<AtomicBool>,
) -> ProbeHandle {
    let (state_tx, mut state_rx) = watch::channel(ProbeState::Phase(TestPhase::IdleLatency));

    let join_handle = tokio::spawn(async move {
        let client = reqwest::Client::builder()
            .user_agent("HowFaSt-Probe/0.2.0")
            .timeout(Duration::from_millis(1500))
            .pool_max_idle_per_host(1)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        let mut urls = candidate_urls;
        urls.push("https://cp.cloudflare.com/generate_204".to_string());

        let mut active_url = urls.last().cloned().unwrap_or_default();
        for url in &urls {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            if client.get(url).send().await.is_ok() {
                active_url = url.clone();
                break;
            }
        }

        let mut idle_samples: Vec<Option<f64>> = Vec::new();
        let mut dl_samples: Vec<Option<f64>> = Vec::new();
        let mut ul_samples: Vec<Option<f64>> = Vec::new();
        let mut seq: u64 = 0;

        let interval = Duration::from_millis(interval_ms.max(50));

        loop {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let current_state = *state_rx.borrow();
            let phase = match current_state {
                ProbeState::Stop => break,
                ProbeState::Phase(p) => p,
            };

            seq += 1;
            let sep = if active_url.contains('?') { '&' } else { '?' };
            let probe_url = format!("{}{}hf_seq={}", active_url, sep, seq);

            let t0 = Instant::now();
            let result = client.get(&probe_url).send().await;
            let rtt = match result {
                Ok(resp) => {
                    let _ = resp.bytes().await;
                    Some(t0.elapsed().as_secs_f64() * 1000.0)
                }
                Err(_) => None,
            };

            if cancel.load(Ordering::Relaxed) || matches!(*state_rx.borrow(), ProbeState::Stop) {
                break;
            }

            match phase {
                TestPhase::IdleLatency => idle_samples.push(rtt),
                TestPhase::Download => dl_samples.push(rtt),
                TestPhase::Upload => ul_samples.push(rtt),
                _ => {}
            }

            let _ = tx.send(TelemetryEvent::LatencySample {
                phase,
                elapsed_ms: start_instant.elapsed().as_millis() as u64,
                rtt_ms: rtt,
                timed_out: rtt.is_none(),
            });

            let spent = t0.elapsed();
            if spent < interval {
                tokio::select! {
                    _ = tokio::time::sleep(interval - spent) => {}
                    _ = state_rx.changed() => {}
                }
            }
        }

        let idle = compute_latency_stats(&idle_samples);
        let download = compute_latency_stats(&dl_samples);
        let upload = compute_latency_stats(&ul_samples);

        let total = idle.total_probes + download.total_probes + upload.total_probes;
        let lost = idle.lost_probes + download.lost_probes + upload.lost_probes;
        let overall_loss_pct = if total > 0 {
            (lost as f64 / total as f64) * 100.0
        } else {
            0.0
        };

        ProbeReport {
            idle,
            download,
            upload,
            overall_loss_pct,
        }
    });

    ProbeHandle {
        state_tx,
        join_handle,
    }
}

