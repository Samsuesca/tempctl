use anyhow::Result;
use sysinfo::Components;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct SensorReading {
    pub name: String,
    pub temperature: f64,
    pub sensor_type: SensorType,
    pub critical_temp: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SensorType {
    Cpu,
    Gpu,
    Battery,
    Storage,
    System,
    Io,
    Unknown,
}

impl std::fmt::Display for SensorType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SensorType::Cpu => write!(f, "CPU"),
            SensorType::Gpu => write!(f, "GPU"),
            SensorType::Battery => write!(f, "Battery"),
            SensorType::Storage => write!(f, "Storage"),
            SensorType::System => write!(f, "System"),
            SensorType::Io => write!(f, "I/O"),
            SensorType::Unknown => write!(f, "Unknown"),
        }
    }
}

impl SensorReading {
    pub fn thermal_status(&self) -> ThermalStatus {
        if self.temperature >= 90.0 {
            ThermalStatus::Critical
        } else if self.temperature >= 75.0 {
            ThermalStatus::Hot
        } else if self.temperature >= 55.0 {
            ThermalStatus::Warm
        } else {
            ThermalStatus::Normal
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ThermalStatus {
    Normal,
    Warm,
    Hot,
    Critical,
}

impl std::fmt::Display for ThermalStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThermalStatus::Normal => write!(f, "Normal"),
            ThermalStatus::Warm => write!(f, "Warm"),
            ThermalStatus::Hot => write!(f, "Hot"),
            ThermalStatus::Critical => write!(f, "CRITICAL"),
        }
    }
}

fn classify_sensor(name: &str) -> SensorType {
    let lower = name.to_lowercase();
    if lower.contains("cpu") || lower.contains("core") || lower.contains("package")
        || lower.contains("tctl") || lower.contains("tdie") || lower.contains("tccd")
    {
        SensorType::Cpu
    } else if lower.contains("gpu") || lower.contains("edge") || lower.contains("junction")
        || lower.contains("radeon") || lower.contains("nvidia") || lower.contains("nouveau")
    {
        SensorType::Gpu
    } else if lower.contains("bat") {
        SensorType::Battery
    } else if lower.contains("ssd") || lower.contains("nvme") || lower.contains("disk")
        || lower.contains("composite")
    {
        SensorType::Storage
    } else if lower.contains("thunderbolt") || lower.contains("usb") || lower.contains("pci") {
        SensorType::Io
    } else {
        SensorType::System
    }
}

pub struct ThermalBackend;

impl ThermalBackend {
    pub fn read_all_sensors() -> Result<Vec<SensorReading>> {
        let components = Components::new_with_refreshed_list();
        let mut readings = Vec::new();

        for component in &components {
            let name = component.label().to_string();
            let temp = match component.temperature() {
                Some(t) => t as f64,
                None => continue,
            };
            let critical = component.critical().map(|c| c as f64);
            let sensor_type = classify_sensor(&name);

            readings.push(SensorReading {
                name,
                temperature: temp,
                sensor_type,
                critical_temp: critical,
            });
        }

        // Also try to read from Linux thermal zones if sysinfo returned nothing
        if readings.is_empty() {
            readings = Self::read_linux_thermal_zones()?;
        }

        Ok(readings)
    }

    pub fn read_sensors_by_type(filter: &SensorType) -> Result<Vec<SensorReading>> {
        let all = Self::read_all_sensors()?;
        Ok(all.into_iter().filter(|s| &s.sensor_type == filter).collect())
    }

    pub fn read_sensors_by_component(component: &str) -> Result<Vec<SensorReading>> {
        let sensor_type = match component.to_lowercase().as_str() {
            "cpu" => SensorType::Cpu,
            "gpu" => SensorType::Gpu,
            "battery" | "bat" => SensorType::Battery,
            "storage" | "ssd" | "nvme" => SensorType::Storage,
            "system" | "board" | "mainboard" => SensorType::System,
            "io" => SensorType::Io,
            _ => {
                // Try to find by name substring
                let all = Self::read_all_sensors()?;
                return Ok(all
                    .into_iter()
                    .filter(|s| s.name.to_lowercase().contains(&component.to_lowercase()))
                    .collect());
            }
        };
        Self::read_sensors_by_type(&sensor_type)
    }

    pub fn get_summary() -> Result<HashMap<String, f64>> {
        let readings = Self::read_all_sensors()?;
        let mut summary = HashMap::new();

        // Group by type and take the max temperature for each
        let mut type_temps: HashMap<String, Vec<f64>> = HashMap::new();
        for reading in &readings {
            type_temps
                .entry(reading.sensor_type.to_string())
                .or_default()
                .push(reading.temperature);
        }

        for (type_name, temps) in type_temps {
            if let Some(max) = temps.iter().cloned().reduce(f64::max) {
                summary.insert(type_name, max);
            }
        }

        Ok(summary)
    }

    #[cfg(target_os = "linux")]
    fn read_linux_thermal_zones() -> Result<Vec<SensorReading>> {
        let mut readings = Vec::new();
        let thermal_path = std::path::Path::new("/sys/class/thermal");

        if thermal_path.exists() {
            if let Ok(entries) = std::fs::read_dir(thermal_path) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let name = entry.file_name().to_string_lossy().to_string();

                    if !name.starts_with("thermal_zone") {
                        continue;
                    }

                    let type_path = path.join("type");
                    let temp_path = path.join("temp");

                    if let (Ok(type_str), Ok(temp_str)) = (
                        std::fs::read_to_string(&type_path),
                        std::fs::read_to_string(&temp_path),
                    ) {
                        let sensor_name = type_str.trim().to_string();
                        if let Ok(temp_millic) = temp_str.trim().parse::<f64>() {
                            let temp = temp_millic / 1000.0;
                            let sensor_type = classify_sensor(&sensor_name);
                            readings.push(SensorReading {
                                name: sensor_name,
                                temperature: temp,
                                sensor_type,
                                critical_temp: None,
                            });
                        }
                    }
                }
            }
        }

        // Also try hwmon
        let hwmon_path = std::path::Path::new("/sys/class/hwmon");
        if hwmon_path.exists() {
            if let Ok(entries) = std::fs::read_dir(hwmon_path) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let hwmon_name = std::fs::read_to_string(path.join("name"))
                        .unwrap_or_else(|_| "unknown".to_string())
                        .trim()
                        .to_string();

                    for i in 1..=16 {
                        let input_path = path.join(format!("temp{}_input", i));
                        let label_path = path.join(format!("temp{}_label", i));
                        let crit_path = path.join(format!("temp{}_crit", i));

                        if let Ok(temp_str) = std::fs::read_to_string(&input_path) {
                            if let Ok(temp_millic) = temp_str.trim().parse::<f64>() {
                                let temp = temp_millic / 1000.0;
                                let label = std::fs::read_to_string(&label_path)
                                    .map(|s| s.trim().to_string())
                                    .unwrap_or_else(|_| {
                                        format!("{} temp{}", hwmon_name, i)
                                    });
                                let critical = std::fs::read_to_string(&crit_path)
                                    .ok()
                                    .and_then(|s| s.trim().parse::<f64>().ok())
                                    .map(|c| c / 1000.0);

                                let sensor_type = classify_sensor(&label);
                                readings.push(SensorReading {
                                    name: label,
                                    temperature: temp,
                                    sensor_type,
                                    critical_temp: critical,
                                });
                            }
                        }
                    }
                }
            }
        }

        Ok(readings)
    }

    #[cfg(not(target_os = "linux"))]
    fn read_linux_thermal_zones() -> Result<Vec<SensorReading>> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_sensor_cpu() {
        assert_eq!(classify_sensor("CPU Core 0"), SensorType::Cpu);
        assert_eq!(classify_sensor("Package id 0"), SensorType::Cpu);
        assert_eq!(classify_sensor("Tctl"), SensorType::Cpu);
        assert_eq!(classify_sensor("Tdie"), SensorType::Cpu);
    }

    #[test]
    fn test_classify_sensor_gpu() {
        assert_eq!(classify_sensor("GPU Edge"), SensorType::Gpu);
        assert_eq!(classify_sensor("nvidia temp"), SensorType::Gpu);
        assert_eq!(classify_sensor("radeon junction"), SensorType::Gpu);
    }

    #[test]
    fn test_classify_sensor_battery() {
        assert_eq!(classify_sensor("BAT0"), SensorType::Battery);
    }

    #[test]
    fn test_classify_sensor_storage() {
        assert_eq!(classify_sensor("NVMe Composite"), SensorType::Storage);
        assert_eq!(classify_sensor("SSD Controller"), SensorType::Storage);
    }

    #[test]
    fn test_classify_sensor_system() {
        assert_eq!(classify_sensor("some random sensor"), SensorType::System);
    }

    #[test]
    fn test_thermal_status() {
        let reading = SensorReading {
            name: "test".to_string(),
            temperature: 40.0,
            sensor_type: SensorType::Cpu,
            critical_temp: None,
        };
        assert_eq!(reading.thermal_status(), ThermalStatus::Normal);

        let reading = SensorReading {
            name: "test".to_string(),
            temperature: 60.0,
            sensor_type: SensorType::Cpu,
            critical_temp: None,
        };
        assert_eq!(reading.thermal_status(), ThermalStatus::Warm);

        let reading = SensorReading {
            name: "test".to_string(),
            temperature: 80.0,
            sensor_type: SensorType::Cpu,
            critical_temp: None,
        };
        assert_eq!(reading.thermal_status(), ThermalStatus::Hot);

        let reading = SensorReading {
            name: "test".to_string(),
            temperature: 95.0,
            sensor_type: SensorType::Cpu,
            critical_temp: None,
        };
        assert_eq!(reading.thermal_status(), ThermalStatus::Critical);
    }

    #[test]
    fn test_read_all_sensors_does_not_panic() {
        // Should not panic even in environments without sensors
        let result = ThermalBackend::read_all_sensors();
        assert!(result.is_ok());
    }

    #[test]
    fn test_read_sensors_by_component() {
        let result = ThermalBackend::read_sensors_by_component("cpu");
        assert!(result.is_ok());
    }

    #[test]
    fn test_sensor_type_display() {
        assert_eq!(SensorType::Cpu.to_string(), "CPU");
        assert_eq!(SensorType::Gpu.to_string(), "GPU");
        assert_eq!(SensorType::Battery.to_string(), "Battery");
        assert_eq!(SensorType::Storage.to_string(), "Storage");
        assert_eq!(SensorType::System.to_string(), "System");
        assert_eq!(SensorType::Io.to_string(), "I/O");
    }
}
