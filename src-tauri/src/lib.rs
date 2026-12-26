pub mod engine;

use engine::netinfo::{collect_network_info, NetworkInfo};
use engine::{
    discover_servers, run_test, EngineError, EngineKind, ServerInfo, SpeedtestConfig,
    TelemetryEvent, TestPhase,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};
use tokio::sync::mpsc;

#[derive(Default)]
struct AppState {
    active_cancel: Arc<Mutex<Option<Arc<AtomicBool>>>>,
}

#[tauri::command]
async fn list_servers(engine: EngineKind) -> Result<Vec<ServerInfo>, String> {
    discover_servers(engine).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_network_info() -> Result<NetworkInfo, String> {
    Ok(collect_network_info().await)
}

#[tauri::command]
async fn start_speedtest(
    config: SpeedtestConfig,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let cancel = {
        let mut guard = state
            .active_cancel
            .lock()
            .map_err(|_| "Internal state lock error".to_string())?;
        if guard.is_some() {
            return Err("A test is already running.".into());
        }
        let flag = Arc::new(AtomicBool::new(false));
        *guard = Some(flag.clone());
        flag
    };

    let state_slot = state.active_cancel.clone();
    let app_handle = app.clone();

    tauri::async_runtime::spawn(async move {
        let (tx, mut rx) = mpsc::unbounded_channel::<TelemetryEvent>();
        let forward_app = app_handle.clone();

        let forwarder = tauri::async_runtime::spawn(async move {
            while let Some(ev) = rx.recv().await {
                let _ = forward_app.emit("howfast://telemetry", &ev);
            }
        });

        let result = run_test(config, tx, cancel.clone()).await;
        let _ = forwarder.await;

        match result {
            Ok(_) => {}
            Err(EngineError::Cancelled) => {
                let _ = app_handle.emit(
                    "howfast://telemetry",
                    &TelemetryEvent::PhaseChanged {
                        phase: TestPhase::Aborted,
                        message: "Test aborted by user.".into(),
                    },
                );
            }
            Err(e) => {
                let _ = app_handle.emit("howfast://error", e.to_string());
            }
        }

        if let Ok(mut guard) = state_slot.lock() {
            *guard = None;
        }
    });

    Ok(())
}

#[tauri::command]
fn abort_speedtest(state: State<'_, AppState>) -> Result<(), String> {
    let guard = state
        .active_cancel
        .lock()
        .map_err(|_| "Internal state lock error".to_string())?;
    if let Some(ref flag) = *guard {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            list_servers,
            get_network_info,
            start_speedtest,
            abort_speedtest
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
