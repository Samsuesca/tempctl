use anyhow::Result;
use chrono::{DateTime, Local};
use sysinfo::System;

#[derive(Debug, Clone)]
pub struct ThrottleStatus {
    pub is_throttling: bool,
    pub current_freq_mhz: f64,
    pub max_freq_mhz: f64,
    pub performance_pct: f64,
    pub thermal_pressure: ThermalPressure,
}

#[derive(Debug, Clone)]
pub enum ThermalPressure {
    None,
    Light,
    Moderate,
    Heavy,
    Critical,
}

impl std::fmt::Display for ThermalPressure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThermalPressure::None => write!(f, "None"),
            ThermalPressure::Light => write!(f, "Light"),
            ThermalPressure::Moderate => write!(f, "Moderate"),
            ThermalPressure::Heavy => write!(f, "Heavy"),
            ThermalPressure::Critical => write!(f, "Critical"),
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ThrottleEvent {
    pub timestamp: DateTime<Local>,
    pub duration_secs: u64,
    pub max_temp: f64,
    pub cause: String,
}

pub struct ThrottleDetector;

impl ThrottleDetector {
    pub fn check() -> Result<ThrottleStatus> {
        let mut sys = System::new();
        sys.refresh_cpu_all();

        // Wait a bit for accurate frequency reading
        std::thread::sleep(std::time::Duration::from_millis(200));
        sys.refresh_cpu_all();

        let cpus = sys.cpus();
        if cpus.is_empty() {
            return Ok(ThrottleStatus {
                is_throttling: false,
                current_freq_mhz: 0.0,
                max_freq_mhz: 0.0,
                performance_pct: 100.0,
                thermal_pressure: ThermalPressure::None,
            });
        }

        let current_freq: f64 = cpus.iter().map(|c| c.frequency() as f64).sum::<f64>()
            / cpus.len() as f64;

        // Try to get max frequency from various sources
        let max_freq = Self::get_max_frequency().unwrap_or(current_freq);

        let performance_pct = if max_freq > 0.0 {
            (current_freq / max_freq * 100.0).min(100.0)
        } else {
            100.0
        };

        let is_throttling = performance_pct < 85.0;

        let thermal_pressure = if performance_pct >= 95.0 {
            ThermalPressure::None
        } else if performance_pct >= 85.0 {
            ThermalPressure::Light
        } else if performance_pct >= 70.0 {
            ThermalPressure::Moderate
        } else if performance_pct >= 50.0 {
            ThermalPressure::Heavy
        } else {
            ThermalPressure::Critical
        };

        Ok(ThrottleStatus {
            is_throttling,
            current_freq_mhz: current_freq,
            max_freq_mhz: max_freq,
            performance_pct,
            thermal_pressure,
        })
    }

    fn get_max_frequency() -> Option<f64> {
        // Try Linux cpufreq
        #[cfg(target_os = "linux")]
        {
            if let Ok(content) =
                std::fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq")
            {
                if let Ok(khz) = content.trim().parse::<f64>() {
                    return Some(khz / 1000.0); // Convert KHz to MHz
                }
            }
            // Try scaling_max_freq as fallback
            if let Ok(content) =
                std::fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq")
            {
                if let Ok(khz) = content.trim().parse::<f64>() {
                    return Some(khz / 1000.0);
                }
            }
        }

        // Try sysctl on macOS
        #[cfg(target_os = "macos")]
        {
            if let Ok(output) = std::process::Command::new("sysctl")
                .arg("-n")
                .arg("hw.cpufrequency_max")
                .output()
            {
                if let Ok(freq_str) = String::from_utf8(output.stdout) {
                    if let Ok(hz) = freq_str.trim().parse::<f64>() {
                        return Some(hz / 1_000_000.0); // Convert Hz to MHz
                    }
                }
            }
        }

        None
    }

    pub fn get_cpu_usage() -> f64 {
        let mut sys = System::new();
        sys.refresh_cpu_all();
        std::thread::sleep(std::time::Duration::from_millis(200));
        sys.refresh_cpu_all();

        let cpus = sys.cpus();
        if cpus.is_empty() {
            return 0.0;
        }
        cpus.iter().map(|c| c.cpu_usage() as f64).sum::<f64>() / cpus.len() as f64
    }
}
