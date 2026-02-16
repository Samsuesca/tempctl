use colored::*;

use crate::fans::FanInfo;
use crate::history::TemperatureRecord;
use crate::smc::{SensorReading, ThermalStatus};
use crate::throttle::ThrottleStatus;

pub enum TempUnit {
    Celsius,
    Fahrenheit,
}

impl TempUnit {
    pub fn convert(&self, celsius: f64) -> f64 {
        match self {
            TempUnit::Celsius => celsius,
            TempUnit::Fahrenheit => celsius * 9.0 / 5.0 + 32.0,
        }
    }

    pub fn symbol(&self) -> &str {
        match self {
            TempUnit::Celsius => "C",
            TempUnit::Fahrenheit => "F",
        }
    }
}

fn status_indicator(status: &ThermalStatus) -> ColoredString {
    match status {
        ThermalStatus::Normal => "OK".green(),
        ThermalStatus::Warm => "Warm".yellow(),
        ThermalStatus::Hot => "Hot".red(),
        ThermalStatus::Critical => "CRITICAL".red().bold(),
    }
}

fn format_temp(temp: f64, unit: &TempUnit) -> String {
    let converted = unit.convert(temp);
    format!("{:.1}°{}", converted, unit.symbol())
}

fn color_temp(celsius: f64, formatted: &str) -> ColoredString {
    if celsius >= 80.0 {
        formatted.to_string().red()
    } else if celsius >= 60.0 {
        formatted.to_string().yellow()
    } else {
        formatted.to_string().green()
    }
}

pub fn print_status(readings: &[SensorReading], fans: &[FanInfo], throttle: &ThrottleStatus, unit: &TempUnit) {
    let width = 58;
    let border_top = format!("╭─{}─╮", "─".repeat(width));
    let border_mid = format!("├─{}─┤", "─".repeat(width));
    let border_bot = format!("╰─{}─╯", "─".repeat(width));

    println!("{}", border_top.cyan());
    println!(
        "{} {:^width$} {}",
        "│".cyan(),
        "THERMAL STATUS".bold().cyan(),
        "│".cyan(),
        width = width
    );
    println!("{}", border_mid.cyan());

    if readings.is_empty() {
        println!(
            "{} {:<width$} {}",
            "│".cyan(),
            "  No thermal sensors detected".yellow(),
            "│".cyan(),
            width = width
        );
    } else {
        for reading in readings {
            let status = reading.thermal_status();
            let indicator = status_indicator(&status);
            let temp_str = color_temp(reading.temperature, &format_temp(reading.temperature, unit));

            let line = format!(
                "  {:<30} {}  {}",
                reading.name, temp_str, indicator
            );
            println!("{} {:<width$} {}", "│".cyan(), line, "│".cyan(), width = width);
        }
    }

    println!("{}{:>width$}{}", "│".cyan(), " ", "│".cyan(), width = width + 2);

    // Fan info
    if fans.is_empty() {
        println!(
            "{} {:<width$} {}",
            "│".cyan(),
            "  Fans: No fan data available",
            "│".cyan(),
            width = width
        );
    } else {
        let total_rpm: u32 = fans.iter().map(|f| f.current_rpm).sum();
        let avg_pct: f64 = fans.iter().map(|f| f.speed_percent).sum::<f64>() / fans.len() as f64;
        let fan_line = format!(
            "  Fans: {:>6} RPM ({:.0}%)",
            format_number(total_rpm / fans.len() as u32),
            avg_pct
        );
        println!("{} {:<width$} {}", "│".cyan(), fan_line, "│".cyan(), width = width);
    }

    println!("{}{:>width$}{}", "│".cyan(), " ", "│".cyan(), width = width + 2);

    // Throttle info
    let throttle_line = if throttle.is_throttling {
        format!(
            "  Throttling: {} Active",
            "!!".red()
        )
    } else {
        format!("  Throttling: {} None", "OK".green())
    };
    println!("{} {:<width$} {}", "│".cyan(), throttle_line, "│".cyan(), width = width);

    let pressure_line = format!("  Thermal Pressure: {}", throttle.thermal_pressure);
    println!("{} {:<width$} {}", "│".cyan(), pressure_line, "│".cyan(), width = width);

    println!("{}", border_bot.cyan());
}

pub fn print_fans(fans: &[FanInfo]) {
    println!("{}", "Fan Status:".bold().cyan());
    println!();

    if fans.is_empty() {
        println!("{}", "  No fan data available.".yellow());
        println!("  This may be normal on systems without fan sensors");
        println!("  or in virtualized environments.");
        return;
    }

    // Table header
    println!(
        "╭─{}─┬─{}─┬─{}─┬─{}─╮",
        "─".repeat(14),
        "─".repeat(9),
        "─".repeat(9),
        "─".repeat(9)
    );
    println!(
        "│ {:<14} │ {:>9} │ {:>9} │ {:>9} │",
        "Fan".bold().cyan(),
        "RPM".bold().cyan(),
        "Max RPM".bold().cyan(),
        "Speed".bold().cyan()
    );
    println!(
        "├─{}─┼─{}─┼─{}─┼─{}─┤",
        "─".repeat(14),
        "─".repeat(9),
        "─".repeat(9),
        "─".repeat(9)
    );

    for fan in fans {
        println!(
            "│ {:<14} │ {:>9} │ {:>9} │ {:>8}% │",
            fan.name,
            format_number(fan.current_rpm),
            format_number(fan.max_rpm),
            format!("{:.0}", fan.speed_percent)
        );
    }

    println!(
        "╰─{}─┴─{}─┴─{}─┴─{}─╯",
        "─".repeat(14),
        "─".repeat(9),
        "─".repeat(9),
        "─".repeat(9)
    );

    println!();
    println!(
        "Fan Mode: {}",
        crate::fans::FanMonitor::get_fan_mode()
    );
    println!(
        "Noise Level: {}",
        crate::fans::FanMonitor::get_noise_level(fans)
    );
}

pub fn print_fan_curve() {
    let curve = crate::fans::FanMonitor::get_fan_curve();

    println!("{}", "Fan Curve (Temperature -> Speed):".bold().cyan());
    println!();

    for (temp, speed) in &curve {
        let bar_len = (*speed as usize) / 5;
        let bar = "█".repeat(bar_len);
        let label = if *speed == 20 {
            " (idle)"
        } else if *speed == 100 {
            " (max)"
        } else {
            ""
        };
        let colored_bar = if *temp >= 80 {
            bar.red()
        } else if *temp >= 60 {
            bar.yellow()
        } else {
            bar.green()
        };
        println!(
            "  {:>3}°C {} {:>3}%{}",
            temp,
            colored_bar,
            speed,
            label
        );
    }
}

pub fn print_throttle_status(status: &ThrottleStatus) {
    println!("{}", "Throttling Analysis:".bold().cyan());
    println!();

    if status.is_throttling {
        println!(
            "  Current Status:   {} {}",
            "!!".red(),
            "THROTTLING ACTIVE".red().bold()
        );
    } else {
        println!(
            "  Current Status:   {} {}",
            "OK".green(),
            "No throttling".green()
        );
    }

    println!(
        "  CPU Frequency:    {:.0} MHz{}",
        status.current_freq_mhz,
        if status.is_throttling {
            format!(" (reduced from {:.0} MHz)", status.max_freq_mhz)
        } else {
            String::new()
        }
    );
    println!(
        "  Performance:      ~{:.0}% of maximum",
        status.performance_pct
    );
    println!("  Thermal Pressure: {}", status.thermal_pressure);
}

pub fn print_sensors(readings: &[SensorReading], unit: &TempUnit) {
    println!("{}", "Available Thermal Sensors:".bold().cyan());
    println!();

    if readings.is_empty() {
        println!("{}", "  No thermal sensors detected.".yellow());
        println!("  This may be normal in virtualized environments.");
        return;
    }

    // Table
    println!(
        "╭─{}─┬─{}─┬─{}─╮",
        "─".repeat(30),
        "─".repeat(12),
        "─".repeat(12)
    );
    println!(
        "│ {:<30} │ {:>12} │ {:<12} │",
        "Sensor Name".bold().cyan(),
        "Current".bold().cyan(),
        "Type".bold().cyan()
    );
    println!(
        "├─{}─┼─{}─┼─{}─┤",
        "─".repeat(30),
        "─".repeat(12),
        "─".repeat(12)
    );

    for reading in readings {
        let temp_str = color_temp(reading.temperature, &format_temp(reading.temperature, unit));
        println!(
            "│ {:<30} │ {:>12} │ {:<12} │",
            truncate(&reading.name, 30),
            temp_str,
            reading.sensor_type.to_string()
        );
    }

    println!(
        "╰─{}─┴─{}─┴─{}─╯",
        "─".repeat(30),
        "─".repeat(12),
        "─".repeat(12)
    );

    println!();
    println!("Total sensors: {}", readings.len());
}

pub fn print_history_chart(records: &[TemperatureRecord], unit: &TempUnit) {
    if records.is_empty() {
        println!("{}", "No historical data available.".yellow());
        println!("Run 'tempctl status' periodically to collect data,");
        println!("or use 'tempctl status --watch' to auto-record.");
        return;
    }

    let temps_celsius: Vec<f64> = records.iter().map(|r| r.temperature).collect();
    let temps: Vec<f64> = records.iter().map(|r| unit.convert(r.temperature)).collect();
    let min_temp = temps.iter().cloned().reduce(f64::min).unwrap_or(0.0);
    let max_temp = temps.iter().cloned().reduce(f64::max).unwrap_or(100.0);
    let avg_temp: f64 = temps.iter().sum::<f64>() / temps.len() as f64;

    // Get the sensor name for the title
    let sensor_name = records
        .first()
        .map(|r| r.sensor_name.as_str())
        .unwrap_or("Temperature");

    let first_time = records.first().unwrap().timestamp;
    let last_time = records.last().unwrap().timestamp;

    println!(
        "{} ({} to {}):",
        format!("{} History", sensor_name).bold().cyan(),
        first_time.format("%H:%M"),
        last_time.format("%H:%M")
    );
    println!();

    // ASCII chart
    let chart_height = 10;
    let chart_width = 50.min(temps.len());
    let range = (max_temp - min_temp).max(1.0);

    // Downsample if needed (keep both converted and celsius values in sync)
    let (sampled, sampled_celsius): (Vec<f64>, Vec<f64>) = if temps.len() > chart_width {
        let step = temps.len() as f64 / chart_width as f64;
        (0..chart_width)
            .map(|i| {
                let idx = (i as f64 * step) as usize;
                let idx = idx.min(temps.len() - 1);
                (temps[idx], temps_celsius[idx])
            })
            .unzip()
    } else {
        (temps.clone(), temps_celsius.clone())
    };

    for row in (0..chart_height).rev() {
        let threshold = min_temp + range * row as f64 / (chart_height - 1) as f64;
        let label = format!("{:>5.0}°{}", threshold, unit.symbol());

        let mut line = String::new();
        for (val, celsius) in sampled.iter().zip(sampled_celsius.iter()) {
            if *val >= threshold {
                if *celsius >= 80.0 {
                    line.push_str(&"█".red().to_string());
                } else if *celsius >= 60.0 {
                    line.push_str(&"█".yellow().to_string());
                } else {
                    line.push_str(&"█".green().to_string());
                }
            } else {
                line.push('░');
            }
        }

        if row == chart_height - 1 || row == 0 || row == chart_height / 2 {
            println!("  {}│{}", label, line);
        } else {
            println!("  {:>6}│{}", "", line);
        }
    }

    println!("  {:>6}╰{}", "", "─".repeat(sampled.len()));

    println!();
    println!(
        "  Average: {:.1}°{} | Peak: {:.1}°{} | Min: {:.1}°{}",
        avg_temp,
        unit.symbol(),
        max_temp,
        unit.symbol(),
        min_temp,
        unit.symbol()
    );
}

pub fn print_power_analysis(readings: &[SensorReading], records: &[TemperatureRecord]) {
    println!("{}", "Power-Temperature Analysis:".bold().cyan());
    println!();

    println!("  Current:");
    for reading in readings {
        println!("    {:<20} {:.1}°C", reading.name, reading.temperature);
    }

    if records.is_empty() {
        println!();
        println!("{}", "  No historical data for correlation analysis.".yellow());
        println!("  Record data with 'tempctl status --watch' first.");
        return;
    }

    // Compute simple stats from history
    let temps: Vec<f64> = records.iter().map(|r| r.temperature).collect();
    let power_data: Vec<f64> = records
        .iter()
        .filter_map(|r| r.power_draw)
        .collect();

    if !power_data.is_empty() && power_data.len() == temps.len() {
        let correlation = compute_correlation(&temps, &power_data);
        let strength = if correlation.abs() > 0.8 {
            "strong"
        } else if correlation.abs() > 0.5 {
            "moderate"
        } else {
            "weak"
        };

        println!();
        println!("  Correlation:");
        println!(
            "    Power <-> Temperature: r = {:.2} ({})",
            correlation, strength
        );
    }

    println!();
    let avg: f64 = temps.iter().sum::<f64>() / temps.len() as f64;
    let peak = temps.iter().cloned().reduce(f64::max).unwrap_or(0.0);
    println!("  Temperature Stats (from history):");
    println!("    Average: {:.1}°C", avg);
    println!("    Peak:    {:.1}°C", peak);
}

fn compute_correlation(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len() as f64;
    if n < 2.0 {
        return 0.0;
    }

    let mean_x = x.iter().sum::<f64>() / n;
    let mean_y = y.iter().sum::<f64>() / n;

    let mut cov = 0.0;
    let mut var_x = 0.0;
    let mut var_y = 0.0;

    for i in 0..x.len() {
        let dx = x[i] - mean_x;
        let dy = y[i] - mean_y;
        cov += dx * dy;
        var_x += dx * dx;
        var_y += dy * dy;
    }

    let denom = (var_x * var_y).sqrt();
    if denom == 0.0 {
        0.0
    } else {
        cov / denom
    }
}

fn format_number(n: u32) -> String {
    let s = n.to_string();
    let mut result = String::new();
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.push(',');
        }
        result.push(c);
    }
    result.chars().rev().collect()
}

fn truncate(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}...", &s[..max_len - 3])
    }
}
