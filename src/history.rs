use anyhow::{Context, Result};
use chrono::{DateTime, Local, TimeZone};
use rusqlite::{params, Connection};
use std::path::PathBuf;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TemperatureRecord {
    pub timestamp: DateTime<Local>,
    pub sensor_name: String,
    pub temperature: f64,
    pub power_draw: Option<f64>,
}

pub struct HistoryStore {
    conn: Connection,
}

impl HistoryStore {
    pub fn open() -> Result<Self> {
        let db_path = Self::db_path()?;
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create directory: {:?}", parent))?;
        }

        let conn = Connection::open(&db_path)
            .with_context(|| format!("Failed to open database: {:?}", db_path))?;

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS readings (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp INTEGER NOT NULL,
                sensor_name TEXT NOT NULL,
                temperature REAL NOT NULL,
                power_draw REAL
            );
            CREATE INDEX IF NOT EXISTS idx_readings_timestamp ON readings(timestamp);
            CREATE INDEX IF NOT EXISTS idx_readings_sensor ON readings(sensor_name);",
        )?;

        let store = Self { conn };
        // Auto-cleanup records older than 30 days
        let thirty_days = 30 * 86400;
        if let Err(e) = store.cleanup_old(thirty_days) {
            eprintln!("Warning: failed to cleanup old records: {}", e);
        }
        Ok(store)
    }

    fn db_path() -> Result<PathBuf> {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        Ok(PathBuf::from(home).join(".tempctl").join("history.db"))
    }

    pub fn record(&self, sensor_name: &str, temperature: f64, power_draw: Option<f64>) -> Result<()> {
        let now = Local::now().timestamp();
        self.conn.execute(
            "INSERT INTO readings (timestamp, sensor_name, temperature, power_draw)
             VALUES (?1, ?2, ?3, ?4)",
            params![now, sensor_name, temperature, power_draw],
        )?;
        Ok(())
    }

    pub fn record_batch(&self, readings: &[(String, f64, Option<f64>)]) -> Result<()> {
        let now = Local::now().timestamp();
        let tx = self.conn.unchecked_transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO readings (timestamp, sensor_name, temperature, power_draw)
                 VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (name, temp, power) in readings {
                stmt.execute(params![now, name, temp, power])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn query(
        &self,
        duration_secs: i64,
        sensor_name: Option<&str>,
    ) -> Result<Vec<TemperatureRecord>> {
        let cutoff = Local::now().timestamp() - duration_secs;

        let mut records = Vec::new();

        if let Some(name) = sensor_name {
            let mut stmt = self.conn.prepare(
                "SELECT timestamp, sensor_name, temperature, power_draw
                 FROM readings
                 WHERE timestamp >= ?1 AND sensor_name LIKE ?2
                 ORDER BY timestamp ASC",
            )?;
            let pattern = format!("%{}%", name);
            let rows = stmt.query_map(params![cutoff, pattern], |row| {
                let ts: i64 = row.get(0)?;
                let name: String = row.get(1)?;
                let temp: f64 = row.get(2)?;
                let power: Option<f64> = row.get(3)?;
                Ok((ts, name, temp, power))
            })?;

            for row in rows {
                let (ts, name, temp, power) = row?;
                if let Some(dt) = Local.timestamp_opt(ts, 0).single() {
                    records.push(TemperatureRecord {
                        timestamp: dt,
                        sensor_name: name,
                        temperature: temp,
                        power_draw: power,
                    });
                }
            }
        } else {
            let mut stmt = self.conn.prepare(
                "SELECT timestamp, sensor_name, temperature, power_draw
                 FROM readings
                 WHERE timestamp >= ?1
                 ORDER BY timestamp ASC",
            )?;
            let rows = stmt.query_map(params![cutoff], |row| {
                let ts: i64 = row.get(0)?;
                let name: String = row.get(1)?;
                let temp: f64 = row.get(2)?;
                let power: Option<f64> = row.get(3)?;
                Ok((ts, name, temp, power))
            })?;

            for row in rows {
                let (ts, name, temp, power) = row?;
                if let Some(dt) = Local.timestamp_opt(ts, 0).single() {
                    records.push(TemperatureRecord {
                        timestamp: dt,
                        sensor_name: name,
                        temperature: temp,
                        power_draw: power,
                    });
                }
            }
        }

        Ok(records)
    }

    pub fn get_stats(
        &self,
        duration_secs: i64,
        sensor_name: Option<&str>,
    ) -> Result<HistoryStats> {
        let records = self.query(duration_secs, sensor_name)?;
        if records.is_empty() {
            return Ok(HistoryStats {
                average: 0.0,
                peak: 0.0,
                min: 0.0,
                count: 0,
            });
        }

        let temps: Vec<f64> = records.iter().map(|r| r.temperature).collect();
        let sum: f64 = temps.iter().sum();
        let count = temps.len();

        Ok(HistoryStats {
            average: sum / count as f64,
            peak: temps.iter().cloned().reduce(f64::max).unwrap_or(0.0),
            min: temps.iter().cloned().reduce(f64::min).unwrap_or(0.0),
            count,
        })
    }

    pub fn export_csv(
        &self,
        duration_secs: i64,
        sensor_name: Option<&str>,
        output_path: &str,
    ) -> Result<usize> {
        let records = self.query(duration_secs, sensor_name)?;
        let mut writer = std::fs::File::create(output_path)?;
        use std::io::Write;

        writeln!(writer, "timestamp,sensor_name,temperature,power_draw")?;
        for record in &records {
            writeln!(
                writer,
                "{},{},{:.1},{}",
                record.timestamp.format("%Y-%m-%d %H:%M:%S"),
                record.sensor_name,
                record.temperature,
                record
                    .power_draw
                    .map(|p| format!("{:.2}", p))
                    .unwrap_or_default()
            )?;
        }

        Ok(records.len())
    }

    pub fn cleanup_old(&self, max_age_secs: i64) -> Result<usize> {
        let cutoff = Local::now().timestamp() - max_age_secs;
        let deleted = self
            .conn
            .execute("DELETE FROM readings WHERE timestamp < ?1", params![cutoff])?;
        Ok(deleted)
    }
}

#[derive(Debug)]
pub struct HistoryStats {
    pub average: f64,
    pub peak: f64,
    pub min: f64,
    pub count: usize,
}

pub fn parse_duration(s: &str) -> Result<i64> {
    let s = s.trim().to_lowercase();
    if let Some(val) = s.strip_suffix('s') {
        return val.parse::<i64>().context("Invalid duration");
    }
    if let Some(val) = s.strip_suffix('m') {
        return Ok(val.parse::<i64>().context("Invalid duration")? * 60);
    }
    if let Some(val) = s.strip_suffix('h') {
        return Ok(val.parse::<i64>().context("Invalid duration")? * 3600);
    }
    if let Some(val) = s.strip_suffix('d') {
        return Ok(val.parse::<i64>().context("Invalid duration")? * 86400);
    }
    if let Some(val) = s.strip_suffix('w') {
        return Ok(val.parse::<i64>().context("Invalid duration")? * 604800);
    }
    // Default: assume seconds
    s.parse::<i64>().context("Invalid duration format. Use: 30s, 5m, 1h, 1d, 1w")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_duration_seconds() {
        assert_eq!(parse_duration("30s").unwrap(), 30);
        assert_eq!(parse_duration("1s").unwrap(), 1);
    }

    #[test]
    fn test_parse_duration_minutes() {
        assert_eq!(parse_duration("5m").unwrap(), 300);
        assert_eq!(parse_duration("1m").unwrap(), 60);
    }

    #[test]
    fn test_parse_duration_hours() {
        assert_eq!(parse_duration("1h").unwrap(), 3600);
        assert_eq!(parse_duration("24h").unwrap(), 86400);
    }

    #[test]
    fn test_parse_duration_days() {
        assert_eq!(parse_duration("1d").unwrap(), 86400);
        assert_eq!(parse_duration("7d").unwrap(), 604800);
    }

    #[test]
    fn test_parse_duration_weeks() {
        assert_eq!(parse_duration("1w").unwrap(), 604800);
    }

    #[test]
    fn test_parse_duration_plain_number() {
        assert_eq!(parse_duration("120").unwrap(), 120);
    }

    #[test]
    fn test_parse_duration_invalid() {
        assert!(parse_duration("abc").is_err());
    }

    #[test]
    fn test_history_store_open_and_record() {
        let store = HistoryStore::open().unwrap();
        store.record("test_sensor", 45.5, None).unwrap();
        store.record("test_sensor", 50.0, Some(12.5)).unwrap();

        let records = store.query(3600, Some("test_sensor")).unwrap();
        assert!(records.len() >= 2);
    }

    #[test]
    fn test_history_store_batch() {
        let store = HistoryStore::open().unwrap();
        let batch = vec![
            ("sensor_a".to_string(), 40.0, None),
            ("sensor_b".to_string(), 55.0, Some(10.0)),
        ];
        store.record_batch(&batch).unwrap();

        let records = store.query(3600, None).unwrap();
        assert!(!records.is_empty());
    }

    #[test]
    fn test_history_stats() {
        let store = HistoryStore::open().unwrap();
        store.record("stats_test", 40.0, None).unwrap();
        store.record("stats_test", 60.0, None).unwrap();
        store.record("stats_test", 80.0, None).unwrap();

        let stats = store.get_stats(3600, Some("stats_test")).unwrap();
        assert!(stats.count >= 3);
        assert!(stats.peak >= 80.0);
        assert!(stats.min <= 40.0);
    }

    #[test]
    fn test_export_csv() {
        let store = HistoryStore::open().unwrap();
        store.record("csv_test", 55.5, None).unwrap();

        let path = "/tmp/tempctl_test_unit.csv";
        let count = store.export_csv(3600, Some("csv_test"), path).unwrap();
        assert!(count >= 1);

        let contents = std::fs::read_to_string(path).unwrap();
        assert!(contents.contains("timestamp,sensor_name,temperature,power_draw"));
        assert!(contents.contains("csv_test"));

        let _ = std::fs::remove_file(path);
    }
}
