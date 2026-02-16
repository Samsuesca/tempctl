use anyhow::Result;

#[derive(Debug, Clone)]
pub struct FanInfo {
    pub name: String,
    pub current_rpm: u32,
    pub max_rpm: u32,
    pub speed_percent: f64,
}

pub struct FanMonitor;

impl FanMonitor {
    pub fn read_fans() -> Result<Vec<FanInfo>> {
        #[cfg(target_os = "linux")]
        {
            return Self::read_linux_fans();
        }

        #[cfg(target_os = "macos")]
        {
            return Self::read_macos_fans();
        }

        #[allow(unreachable_code)]
        Ok(Vec::new())
    }

    #[cfg(target_os = "linux")]
    fn read_linux_fans() -> Result<Vec<FanInfo>> {
        let mut fans = Vec::new();
        let hwmon_path = std::path::Path::new("/sys/class/hwmon");

        if !hwmon_path.exists() {
            return Ok(fans);
        }

        if let Ok(entries) = std::fs::read_dir(hwmon_path) {
            for entry in entries.flatten() {
                let path = entry.path();
                let hwmon_name = std::fs::read_to_string(path.join("name"))
                    .unwrap_or_else(|_| "unknown".to_string())
                    .trim()
                    .to_string();

                for i in 1..=8 {
                    let input_path = path.join(format!("fan{}_input", i));
                    let max_path = path.join(format!("fan{}_max", i));
                    let label_path = path.join(format!("fan{}_label", i));

                    if let Ok(rpm_str) = std::fs::read_to_string(&input_path) {
                        if let Ok(rpm) = rpm_str.trim().parse::<u32>() {
                            let label = std::fs::read_to_string(&label_path)
                                .map(|s| s.trim().to_string())
                                .unwrap_or_else(|_| format!("{} Fan {}", hwmon_name, i));

                            let max_rpm = std::fs::read_to_string(&max_path)
                                .ok()
                                .and_then(|s| s.trim().parse::<u32>().ok())
                                .unwrap_or(6000);

                            let speed_percent = if max_rpm > 0 {
                                (rpm as f64 / max_rpm as f64 * 100.0).min(100.0)
                            } else {
                                0.0
                            };

                            fans.push(FanInfo {
                                name: label,
                                current_rpm: rpm,
                                max_rpm,
                                speed_percent,
                            });
                        }
                    }
                }
            }
        }

        Ok(fans)
    }

    #[cfg(target_os = "macos")]
    fn read_macos_fans() -> Result<Vec<FanInfo>> {
        // On macOS, we would use IOKit/SMC to read fan data
        // SMC keys: F0Ac (Fan 0 actual), F1Ac (Fan 1 actual), etc.
        // For now, return empty - would need IOKit FFI bindings
        Ok(Vec::new())
    }

    pub fn get_fan_mode() -> &'static str {
        "Automatic (controlled by OS)"
    }

    pub fn get_noise_level(fans: &[FanInfo]) -> &'static str {
        if fans.is_empty() {
            return "N/A";
        }
        let avg_pct: f64 = fans.iter().map(|f| f.speed_percent).sum::<f64>() / fans.len() as f64;
        if avg_pct < 30.0 {
            "Silent"
        } else if avg_pct < 50.0 {
            "Quiet"
        } else if avg_pct < 70.0 {
            "Moderate"
        } else if avg_pct < 85.0 {
            "Loud"
        } else {
            "Very Loud"
        }
    }

    pub fn get_fan_curve() -> Vec<(u32, u32)> {
        // Typical fan curve: (temperature °C, speed %)
        vec![
            (0, 20),
            (40, 30),
            (50, 40),
            (60, 50),
            (70, 70),
            (80, 85),
            (90, 95),
            (95, 100),
        ]
    }
}
