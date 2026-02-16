use anyhow::Result;
use crate::smc::{SensorReading, SensorType, ThermalBackend};

pub struct SensorManager;

impl SensorManager {
    pub fn list_all() -> Result<Vec<SensorReading>> {
        ThermalBackend::read_all_sensors()
    }

    pub fn list_active() -> Result<Vec<SensorReading>> {
        let all = Self::list_all()?;
        Ok(all.into_iter().filter(|s| s.temperature > 0.0).collect())
    }

    pub fn list_by_type(sensor_type: &str) -> Result<Vec<SensorReading>> {
        let filter = match sensor_type.to_lowercase().as_str() {
            "cpu" => SensorType::Cpu,
            "gpu" => SensorType::Gpu,
            "battery" | "bat" => SensorType::Battery,
            "storage" | "ssd" | "nvme" => SensorType::Storage,
            "system" | "board" => SensorType::System,
            "io" => SensorType::Io,
            _ => {
                return ThermalBackend::read_sensors_by_component(sensor_type);
            }
        };
        ThermalBackend::read_sensors_by_type(&filter)
    }

    pub fn get_average_temp(readings: &[SensorReading]) -> f64 {
        if readings.is_empty() {
            return 0.0;
        }
        let sum: f64 = readings.iter().map(|r| r.temperature).sum();
        sum / readings.len() as f64
    }

    pub fn get_max_temp(readings: &[SensorReading]) -> f64 {
        readings
            .iter()
            .map(|r| r.temperature)
            .reduce(f64::max)
            .unwrap_or(0.0)
    }

    pub fn get_min_temp(readings: &[SensorReading]) -> f64 {
        readings
            .iter()
            .map(|r| r.temperature)
            .reduce(f64::min)
            .unwrap_or(0.0)
    }
}
