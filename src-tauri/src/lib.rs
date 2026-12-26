pub mod engine;
pub mod storage;

use engine::netinfo::{collect_network_info, NetworkInfo};
use engine::{
    discover_servers, run_test, EngineError, EngineKind, ServerInfo, SpeedtestConfig,
    TelemetryEvent, TestPhase,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use storage::{Database, HistoryEntry};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::mpsc;

#[derive(Default)]
struct AppState {
    active_cancel: Arc<Mutex<Option<Arc<AtomicBool>>>>,
    latest_net_info: Arc<Mutex<Option<NetworkInfo>>>,
}

#[tauri::command]
async fn list_servers(engine: EngineKind) -> Result<Vec<ServerInfo>, String> {
    discover_servers(engine).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_network_info(state: State<'_, AppState>) -> Result<NetworkInfo, String> {
    let info = collect_network_info().await;
    if let Ok(mut guard) = state.latest_net_info.lock() {
        *guard = Some(info.clone());
    }
    Ok(info)
}

#[tauri::command]
fn get_history(
    engine_filter: Option<String>,
    limit: Option<usize>,
    db: State<'_, Database>,
) -> Result<Vec<HistoryEntry>, String> {
    db.list_measurements(engine_filter.as_deref(), limit.unwrap_or(200))
}

#[tauri::command]
fn delete_history_entry(id: i64, db: State<'_, Database>) -> Result<bool, String> {
    db.delete_measurement(id)
}

#[tauri::command]
fn clear_history(db: State<'_, Database>) -> Result<usize, String> {
    db.clear_measurements()
}

#[tauri::command]
fn export_history_csv(
    engine_filter: Option<String>,
    db: State<'_, Database>,
) -> Result<String, String> {
    db.export_csv(engine_filter.as_deref())
}

#[tauri::command]
async fn start_speedtest(
    config: SpeedtestConfig,
    app: AppHandle,
    state: State<'_, AppState>,
    db: State<'_, Database>,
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
    let net_slot = state.latest_net_info.clone();
    let db_handle = db.inner().clone();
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
            Ok(summary) => {
                let net_snapshot = net_slot.lock().ok().and_then(|g| g.clone());
                if db_handle
                    .insert_measurement(&summary, net_snapshot.as_ref())
                    .is_ok()
                {
                    let _ = app_handle.emit("howfast://history-updated", ());
                }
            }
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
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("HowFaSt"));
            let _ = std::fs::create_dir_all(&data_dir);
            let db_path = data_dir.join("howfast_history.db");
            let db = Database::open(&db_path)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            app.manage(db);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_servers,
            get_network_info,
            get_history,
            delete_history_entry,
            clear_history,
            export_history_csv,
            start_speedtest,
            abort_speedtest
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
