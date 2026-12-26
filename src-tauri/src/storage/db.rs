use crate::engine::netinfo::NetworkInfo;
use crate::engine::{EngineKind, TestSummary};
use chrono::{SecondsFormat, Utc};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: i64,
    pub timestamp: String,
    pub engine: String,
    pub server_name: String,
    pub server_location: String,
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
    pub grade: String,
    pub interface_type: Option<String>,
    pub link_speed: Option<String>,
    pub isp: Option<String>,
    pub asn: Option<String>,
    pub dns_lookup_ms: Option<f64>,
}

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

fn engine_str(kind: EngineKind) -> &'static str {
    match kind {
        EngineKind::Ndt7 => "ndt7",
        EngineKind::LibreSpeed => "librespeed",
    }
}

fn init_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS measurements (
            id                INTEGER PRIMARY KEY AUTOINCREMENT,
            timestamp         TEXT NOT NULL,
            engine            TEXT NOT NULL,
            server_name       TEXT NOT NULL,
            server_location   TEXT NOT NULL,
            download_mbps     REAL NOT NULL,
            upload_mbps       REAL NOT NULL,
            idle_ping_ms      REAL NOT NULL,
            idle_jitter_ms    REAL NOT NULL,
            dl_loaded_ping_ms REAL,
            ul_loaded_ping_ms REAL,
            dl_bloat_ms       REAL NOT NULL,
            ul_bloat_ms       REAL NOT NULL,
            probe_loss_pct    REAL NOT NULL,
            tcp_retrans_pct   REAL,
            grade             TEXT NOT NULL,
            interface_type    TEXT,
            link_speed        TEXT,
            isp               TEXT,
            asn               TEXT,
            dns_lookup_ms     REAL
        );
        CREATE INDEX IF NOT EXISTS idx_measurements_engine ON measurements(engine);
        CREATE INDEX IF NOT EXISTS idx_measurements_ts ON measurements(timestamp DESC);",
    )
    .map_err(|e| format!("Failed to initialize database schema: {}", e))
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<HistoryEntry> {
    Ok(HistoryEntry {
        id: row.get(0)?,
        timestamp: row.get(1)?,
        engine: row.get(2)?,
        server_name: row.get(3)?,
        server_location: row.get(4)?,
        download_mbps: row.get(5)?,
        upload_mbps: row.get(6)?,
        idle_ping_ms: row.get(7)?,
        idle_jitter_ms: row.get(8)?,
        dl_loaded_ping_ms: row.get(9)?,
        ul_loaded_ping_ms: row.get(10)?,
        dl_bloat_ms: row.get(11)?,
        ul_bloat_ms: row.get(12)?,
        probe_loss_pct: row.get(13)?,
        tcp_retrans_pct: row.get(14)?,
        grade: row.get(15)?,
        interface_type: row.get(16)?,
        link_speed: row.get(17)?,
        isp: row.get(18)?,
        asn: row.get(19)?,
        dns_lookup_ms: row.get(20)?,
    })
}

fn csv_escape(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn opt_f64(val: Option<f64>, decimals: usize) -> String {
    match val {
        Some(v) => format!("{:.*}", decimals, v),
        None => String::new(),
    }
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, String> {
        let conn = Connection::open(path)
            .map_err(|e| format!("Failed to open SQLite database: {}", e))?;
        let _ = conn.pragma_update(None, "journal_mode", "WAL");
        init_schema(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory()
            .map_err(|e| format!("Failed to open in-memory SQLite database: {}", e))?;
        init_schema(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn insert_measurement(
        &self,
        summary: &TestSummary,
        net: Option<&NetworkInfo>,
    ) -> Result<HistoryEntry, String> {
        let timestamp = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
        let engine = engine_str(summary.engine).to_string();
        let grade = summary.grade.as_str().to_string();

        let interface_type = net
            .map(|n| n.interface_type.clone())
            .filter(|s| !s.is_empty() && s != "Unknown");
        let link_speed = net.and_then(|n| n.link_speed.clone());
        let isp = net.and_then(|n| n.isp.clone());
        let asn = net.and_then(|n| n.asn.clone());
        let dns_lookup_ms = net.and_then(|n| n.dns_lookup_ms);

        let conn = self
            .conn
            .lock()
            .map_err(|_| "Database lock poisoned".to_string())?;

        conn.execute(
            "INSERT INTO measurements (
                timestamp, engine, server_name, server_location,
                download_mbps, upload_mbps, idle_ping_ms, idle_jitter_ms,
                dl_loaded_ping_ms, ul_loaded_ping_ms, dl_bloat_ms, ul_bloat_ms,
                probe_loss_pct, tcp_retrans_pct, grade,
                interface_type, link_speed, isp, asn, dns_lookup_ms
            ) VALUES (
                ?1, ?2, ?3, ?4,
                ?5, ?6, ?7, ?8,
                ?9, ?10, ?11, ?12,
                ?13, ?14, ?15,
                ?16, ?17, ?18, ?19, ?20
            )",
            params![
                timestamp,
                engine,
                summary.server.name,
                summary.server.location,
                summary.download_mbps,
                summary.upload_mbps,
                summary.idle_ping_ms,
                summary.idle_jitter_ms,
                summary.dl_loaded_ping_ms,
                summary.ul_loaded_ping_ms,
                summary.dl_bloat_ms,
                summary.ul_bloat_ms,
                summary.probe_loss_pct,
                summary.tcp_retrans_pct,
                grade,
                interface_type,
                link_speed,
                isp,
                asn,
                dns_lookup_ms
            ],
        )
        .map_err(|e| format!("Failed to insert measurement: {}", e))?;

        let id = conn.last_insert_rowid();

        Ok(HistoryEntry {
            id,
            timestamp,
            engine,
            server_name: summary.server.name.clone(),
            server_location: summary.server.location.clone(),
            download_mbps: summary.download_mbps,
            upload_mbps: summary.upload_mbps,
            idle_ping_ms: summary.idle_ping_ms,
            idle_jitter_ms: summary.idle_jitter_ms,
            dl_loaded_ping_ms: summary.dl_loaded_ping_ms,
            ul_loaded_ping_ms: summary.ul_loaded_ping_ms,
            dl_bloat_ms: summary.dl_bloat_ms,
            ul_bloat_ms: summary.ul_bloat_ms,
            probe_loss_pct: summary.probe_loss_pct,
            tcp_retrans_pct: summary.tcp_retrans_pct,
            grade,
            interface_type,
            link_speed,
            isp,
            asn,
            dns_lookup_ms,
        })
    }

    pub fn list_measurements(
        &self,
        engine_filter: Option<&str>,
        limit: usize,
    ) -> Result<Vec<HistoryEntry>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "Database lock poisoned".to_string())?;
        let cap = limit.clamp(1, 2000) as i64;

        let select_cols = "id, timestamp, engine, server_name, server_location,
            download_mbps, upload_mbps, idle_ping_ms, idle_jitter_ms,
            dl_loaded_ping_ms, ul_loaded_ping_ms, dl_bloat_ms, ul_bloat_ms,
            probe_loss_pct, tcp_retrans_pct, grade,
            interface_type, link_speed, isp, asn, dns_lookup_ms";

        let rows: Vec<HistoryEntry> = match engine_filter.filter(|s| !s.is_empty()) {
            Some(eng) => {
                let sql = format!(
                    "SELECT {} FROM measurements WHERE engine = ?1 ORDER BY id DESC LIMIT ?2",
                    select_cols
                );
                let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
                let iter = stmt
                    .query_map(params![eng, cap], map_row)
                    .map_err(|e| e.to_string())?;
                iter.collect::<Result<Vec<_>, _>>()
                    .map_err(|e| e.to_string())?
            }
            None => {
                let sql = format!(
                    "SELECT {} FROM measurements ORDER BY id DESC LIMIT ?1",
                    select_cols
                );
                let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
                let iter = stmt
                    .query_map(params![cap], map_row)
                    .map_err(|e| e.to_string())?;
                iter.collect::<Result<Vec<_>, _>>()
                    .map_err(|e| e.to_string())?
            }
        };

        Ok(rows)
    }

    pub fn delete_measurement(&self, id: i64) -> Result<bool, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "Database lock poisoned".to_string())?;
        let affected = conn
            .execute("DELETE FROM measurements WHERE id = ?1", params![id])
            .map_err(|e| format!("Failed to delete measurement: {}", e))?;
        Ok(affected > 0)
    }

    pub fn clear_measurements(&self) -> Result<usize, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "Database lock poisoned".to_string())?;
        let affected = conn
            .execute("DELETE FROM measurements", [])
            .map_err(|e| format!("Failed to clear history: {}", e))?;
        Ok(affected)
    }

    pub fn export_csv(&self, engine_filter: Option<&str>) -> Result<String, String> {
        let rows = self.list_measurements(engine_filter, 2000)?;
        let mut out = String::from(
            "id,timestamp,engine,server_name,server_location,download_mbps,upload_mbps,idle_ping_ms,idle_jitter_ms,dl_loaded_ping_ms,ul_loaded_ping_ms,dl_bloat_ms,ul_bloat_ms,probe_loss_pct,tcp_retrans_pct,grade,interface_type,link_speed,isp,asn,dns_lookup_ms\n",
        );

        for r in rows {
            let line = format!(
                "{},{},{},{},{},{:.2},{:.2},{:.2},{:.2},{},{},{:.2},{:.2},{:.2},{},{},{},{},{},{},{}\n",
                r.id,
                csv_escape(&r.timestamp),
                csv_escape(&r.engine),
                csv_escape(&r.server_name),
                csv_escape(&r.server_location),
                r.download_mbps,
                r.upload_mbps,
                r.idle_ping_ms,
                r.idle_jitter_ms,
                opt_f64(r.dl_loaded_ping_ms, 2),
                opt_f64(r.ul_loaded_ping_ms, 2),
                r.dl_bloat_ms,
                r.ul_bloat_ms,
                r.probe_loss_pct,
                opt_f64(r.tcp_retrans_pct, 2),
                csv_escape(&r.grade),
                csv_escape(r.interface_type.as_deref().unwrap_or("")),
                csv_escape(r.link_speed.as_deref().unwrap_or("")),
                csv_escape(r.isp.as_deref().unwrap_or("")),
                csv_escape(r.asn.as_deref().unwrap_or("")),
                opt_f64(r.dns_lookup_ms, 1),
            );
            out.push_str(&line);
        }

        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{ServerInfo, SteadinessGrade};

    fn sample_summary(engine: EngineKind, name: &str, dl: f64) -> TestSummary {
        TestSummary {
            engine,
            server: ServerInfo {
                id: "srv-1".into(),
                name: name.into(),
                location: "Warsaw, PL".into(),
                host: "test.example.org".into(),
                engine,
                ping_ms: Some(6.2),
                dl_url: "https://example.org/dl".into(),
                ul_url: "https://example.org/ul".into(),
                ping_url: Some("https://example.org/ping".into()),
            },
            download_mbps: dl,
            upload_mbps: 450.5,
            idle_ping_ms: 6.1,
            idle_jitter_ms: 1.2,
            dl_loaded_ping_ms: Some(16.9),
            ul_loaded_ping_ms: Some(8.3),
            dl_bloat_ms: 10.8,
            ul_bloat_ms: 2.2,
            probe_loss_pct: 0.0,
            tcp_retrans_pct: Some(0.25),
            grade: SteadinessGrade::A,
        }
    }

    #[test]
    fn test_insert_list_filter_delete_clear() {
        let db = Database::open_in_memory().unwrap();
        let net = NetworkInfo {
            interface_type: "Ethernet".into(),
            link_speed: Some("1 Gbps".into()),
            isp: Some("Orange Polska".into()),
            asn: Some("AS5617".into()),
            dns_lookup_ms: Some(4.3),
            public_ip: Some("203.0.113.42".into()),
            ..Default::default()
        };

        let e1 = db
            .insert_measurement(&sample_summary(EngineKind::Ndt7, "M-Lab waw03", 900.25), Some(&net))
            .unwrap();
        let _e2 = db
            .insert_measurement(&sample_summary(EngineKind::LibreSpeed, "Poznan, INEA", 780.0), None)
            .unwrap();

        let all = db.list_measurements(None, 50).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].engine, "librespeed");
        assert_eq!(all[1].engine, "ndt7");
        assert_eq!(all[1].isp.as_deref(), Some("Orange Polska"));

        let ndt_only = db.list_measurements(Some("ndt7"), 50).unwrap();
        assert_eq!(ndt_only.len(), 1);
        assert_eq!(ndt_only[0].id, e1.id);

        assert!(db.delete_measurement(e1.id).unwrap());
        assert_eq!(db.list_measurements(None, 50).unwrap().len(), 1);

        let cleared = db.clear_measurements().unwrap();
        assert_eq!(cleared, 1);
        assert!(db.list_measurements(None, 50).unwrap().is_empty());
    }

    #[test]
    fn test_export_csv_escaping_and_privacy() {
        let db = Database::open_in_memory().unwrap();
        let net = NetworkInfo {
            interface_type: "Wi-Fi".into(),
            isp: Some("Fiber, \"Ultra\" Net".into()),
            public_ip: Some("198.51.100.77".into()),
            ..Default::default()
        };

        db.insert_measurement(&sample_summary(EngineKind::Ndt7, "Node, A", 512.34), Some(&net))
            .unwrap();

        let csv = db.export_csv(None).unwrap();
        assert!(csv.contains("\"Node, A\""));
        assert!(csv.contains("\"Warsaw, PL\""));
        assert!(csv.contains("\"Fiber, \"\"Ultra\"\" Net\""));
        // Privacy-by-Default: public IP is never persisted or exported
        assert!(!csv.contains("198.51.100.77"));
    }
}
