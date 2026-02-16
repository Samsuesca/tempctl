use anyhow::Result;
use chrono::Local;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::smc::ThermalBackend;

#[derive(Debug, Clone)]
pub struct AlertConfig {
    pub component: Option<String>,
    pub threshold: f64,
    pub on_throttle: bool,
    pub interval_secs: u64,
}

pub struct AlertDaemon {
    config: AlertConfig,
    running: Arc<AtomicBool>,
}

impl AlertDaemon {
    pub fn new(config: AlertConfig) -> Self {
        Self {
            config,
            running: Arc::new(AtomicBool::new(true)),
        }
    }

    pub fn run(&self) -> Result<()> {
        let running = self.running.clone();

        // Set up ctrl-c handler
        let r = running.clone();
        ctrlc::set_handler(move || {
            r.store(false, Ordering::SeqCst);
        })?;

        let log_path = Self::log_path()?;
        if let Some(parent) = log_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mut log_file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)?;

        writeln!(
            log_file,
            "[{}] Alert daemon started - threshold: {}°C, component: {}",
            Local::now().format("%Y-%m-%d %H:%M:%S"),
            self.config.threshold,
            self.config.component.as_deref().unwrap_or("all")
        )?;

        println!("Alert daemon running (Ctrl+C to stop)");
        println!("  Threshold: {}°C", self.config.threshold);
        println!(
            "  Component: {}",
            self.config.component.as_deref().unwrap_or("all")
        );
        println!("  Log file:  {}", log_path.display());
        println!();

        while running.load(Ordering::SeqCst) {
            if let Err(e) = self.check_and_alert(&mut log_file) {
                eprintln!("Alert check error: {}", e);
            }

            // Sleep in small increments so we can respond to ctrl-c
            for _ in 0..self.config.interval_secs * 10 {
                if !running.load(Ordering::SeqCst) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }

        writeln!(
            log_file,
            "[{}] Alert daemon stopped",
            Local::now().format("%Y-%m-%d %H:%M:%S")
        )?;

        println!("\nAlert daemon stopped.");
        Ok(())
    }

    fn check_and_alert(&self, log_file: &mut std::fs::File) -> Result<()> {
        let readings = if let Some(ref component) = self.config.component {
            ThermalBackend::read_sensors_by_component(component)?
        } else {
            ThermalBackend::read_all_sensors()?
        };

        for reading in &readings {
            if reading.temperature >= self.config.threshold {
                let msg = format!(
                    "[{}] ALERT: {} temperature is {:.1}°C (threshold: {:.1}°C)",
                    Local::now().format("%Y-%m-%d %H:%M:%S"),
                    reading.name,
                    reading.temperature,
                    self.config.threshold,
                );
                eprintln!("{}", msg);
                writeln!(log_file, "{}", msg)?;

                // Try desktop notification
                Self::send_notification(&reading.name, reading.temperature, self.config.threshold);
            }
        }

        if self.config.on_throttle {
            let throttle = crate::throttle::ThrottleDetector::check()?;
            if throttle.is_throttling {
                let msg = format!(
                    "[{}] ALERT: Thermal throttling detected! Performance at {:.0}%",
                    Local::now().format("%Y-%m-%d %H:%M:%S"),
                    throttle.performance_pct,
                );
                eprintln!("{}", msg);
                writeln!(log_file, "{}", msg)?;
            }
        }

        Ok(())
    }

    fn send_notification(sensor: &str, temp: f64, threshold: f64) {
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("osascript")
                .arg("-e")
                .arg(format!(
                    "display notification \"{} is at {:.0}°C (threshold: {:.0}°C)\" with title \"tempctl Alert\"",
                    sensor, temp, threshold
                ))
                .output();
        }

        #[cfg(target_os = "linux")]
        {
            let _ = std::process::Command::new("notify-send")
                .arg("tempctl Alert")
                .arg(format!(
                    "{} is at {:.0}°C (threshold: {:.0}°C)",
                    sensor, temp, threshold
                ))
                .output();
        }
    }

    fn log_path() -> Result<PathBuf> {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        Ok(PathBuf::from(home).join(".tempctl").join("alerts.log"))
    }
}
