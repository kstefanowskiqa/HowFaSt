use howfast_lib::engine::{run_test, EngineKind, SpeedtestConfig, TelemetryEvent, TestPhase};
use std::io::{self, Write};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tokio::sync::mpsc;

#[tokio::main]
async fn main() {
    let mut config = SpeedtestConfig::default();
    let args: Vec<String> = std::env::args().collect();

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--engine" | "-e" => {
                if let Some(val) = args.get(i + 1) {
                    config.engine = match val.to_lowercase().as_str() {
                        "ndt7" | "mlab" => EngineKind::Ndt7,
                        "librespeed" | "libre" | "multi" => EngineKind::LibreSpeed,
                        other => {
                            eprintln!("Unknown engine '{}'. Use 'ndt7' or 'librespeed'.", other);
                            std::process::exit(1);
                        }
                    };
                    i += 1;
                }
            }
            "--duration" | "-d" => {
                if let Some(val) = args.get(i + 1) {
                    if let Ok(sec) = val.parse::<u64>() {
                        config.duration_secs = sec.clamp(3, 30);
                    }
                    i += 1;
                }
            }
            "--streams" | "-s" => {
                if let Some(val) = args.get(i + 1) {
                    if let Ok(n) = val.parse::<usize>() {
                        config.streams = n.clamp(1, 16);
                    }
                    i += 1;
                }
            }
            "--url" => {
                if let Some(val) = args.get(i + 1) {
                    config.custom_server_url = Some(val.clone());
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }

    println!("============================================================");
    println!("  HowFaSt CLI — Engine PoC ({:?}, {}s)", config.engine, config.duration_secs);
    println!("============================================================");

    let (tx, mut rx) = mpsc::unbounded_channel::<TelemetryEvent>();

    let printer = tokio::spawn(async move {
        let mut last_rtt: Option<f64> = None;
        let mut last_retrans: Option<f64> = None;

        while let Some(ev) = rx.recv().await {
            match ev {
                TelemetryEvent::PhaseChanged { phase, message } => {
                    println!("\n[{:?}] {}", phase, message);
                }
                TelemetryEvent::ServerSelected(s) => {
                    let ping_str = s
                        .ping_ms
                        .map(|p| format!(" | probe {:.1} ms", p))
                        .unwrap_or_default();
                    println!("  Node: {} ({}){}", s.name, s.location, ping_str);
                }
                TelemetryEvent::LatencySample { rtt_ms, timed_out, phase, .. } => {
                    if timed_out {
                        last_rtt = None;
                    } else {
                        last_rtt = rtt_ms;
                    }
                    if matches!(phase, TestPhase::IdleLatency) {
                        let rtt_txt = rtt_ms
                            .map(|v| format!("{:6.1} ms", v))
                            .unwrap_or_else(|| "TIMEOUT  ".into());
                        print!("\r  Idle RTT: {}   ", rtt_txt);
                        let _ = io::stdout().flush();
                    }
                }
                TelemetryEvent::TcpStats(stats) => {
                    last_retrans = stats.retrans_rate_pct;
                }
                TelemetryEvent::ThroughputSample { phase, mbps, .. } => {
                    let rtt_txt = last_rtt
                        .map(|v| format!("{:5.1} ms", v))
                        .unwrap_or_else(|| "  n/a  ".into());
                    let ret_txt = last_retrans
                        .map(|v| format!(" | TCP Retrans: {:.2}%", v))
                        .unwrap_or_default();
                    print!(
                        "\r  {:<8} {:7.2} Mbps | Loaded RTT: {}{}   ",
                        format!("{:?}", phase),
                        mbps,
                        rtt_txt,
                        ret_txt
                    );
                    let _ = io::stdout().flush();
                }
                TelemetryEvent::Completed(sum) => {
                    println!("\n\n------------------------------------------------------------");
                    println!("  SUMMARY — HowFaSt ({:?})", sum.engine);
                    println!("------------------------------------------------------------");
                    println!("  Server          : {} ({})", sum.server.name, sum.server.location);
                    println!("  Download        : {:8.2} Mbps", sum.download_mbps);
                    println!("  Upload          : {:8.2} Mbps", sum.upload_mbps);
                    println!("  Idle Ping       : {:8.2} ms  (Jitter: {:.2} ms)", sum.idle_ping_ms, sum.idle_jitter_ms);
                    println!(
                        "  Loaded DL Ping  : {:8}     (+{:.1} ms bloat)",
                        sum.dl_loaded_ping_ms
                            .map(|v| format!("{:.2} ms", v))
                            .unwrap_or_else(|| "n/a".into()),
                        sum.dl_bloat_ms
                    );
                    println!(
                        "  Loaded UL Ping  : {:8}     (+{:.1} ms bloat)",
                        sum.ul_loaded_ping_ms
                            .map(|v| format!("{:.2} ms", v))
                            .unwrap_or_else(|| "n/a".into()),
                        sum.ul_bloat_ms
                    );
                    println!("  Probe Loss      : {:8.2} %", sum.probe_loss_pct);
                    if let Some(r) = sum.tcp_retrans_pct {
                        println!("  TCP Retrans     : {:8.2} %", r);
                    }
                    println!("  Steadiness Grade:     {}", sum.grade.as_str());
                    println!("------------------------------------------------------------");
                }
            }
        }
    });

    match run_test(config, tx, Arc::new(AtomicBool::new(false))).await {
        Ok(_) => {
            let _ = printer.await;
        }
        Err(e) => {
            eprintln!("\n[ERROR] {}", e);
            std::process::exit(1);
        }
    }
}

