mod alert;
mod display;
mod fans;
mod history;
mod sensors;
mod smc;
mod throttle;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use display::TempUnit;

#[derive(Parser)]
#[command(
    name = "tempctl",
    about = "CPU/GPU temperature and thermal management CLI",
    version,
    author = "Angel Samuel Suesca Ríos <suescapsam@gmail.com>"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Show current temperature status
    Status {
        /// Filter by component (cpu, gpu, battery, storage, system)
        #[arg(short, long)]
        component: Option<String>,

        /// Continuous monitoring mode
        #[arg(short, long)]
        watch: bool,

        /// Refresh interval in seconds (used with --watch)
        #[arg(short, long, default_value = "2")]
        interval: u64,

        /// Temperature unit (celsius, fahrenheit)
        #[arg(short, long, default_value = "celsius")]
        unit: String,
    },

    /// Show fan status and information
    Fans {
        /// Show fan speed history
        #[arg(long)]
        history: bool,

        /// Show fan curve
        #[arg(long)]
        curve: bool,
    },

    /// Detect and monitor thermal throttling
    Throttle {
        #[command(subcommand)]
        action: ThrottleAction,
    },

    /// View temperature history
    History {
        /// Filter by component name
        #[arg(short, long)]
        component: Option<String>,

        /// Duration to show (e.g., 30m, 1h, 24h, 7d)
        #[arg(short, long, default_value = "1h")]
        duration: String,

        /// Export to CSV file
        #[arg(short, long)]
        output: Option<String>,
    },

    /// List available thermal sensors
    Sensors {
        /// Show only active sensors (temperature > 0)
        #[arg(short, long)]
        active: bool,

        /// Filter by sensor type (cpu, gpu, battery, storage, system)
        #[arg(short = 't', long = "type")]
        sensor_type: Option<String>,

        /// Temperature unit (celsius, fahrenheit)
        #[arg(short, long, default_value = "celsius")]
        unit: String,
    },

    /// Set temperature alerts
    Alert {
        /// Component to monitor (cpu, gpu, battery, etc.)
        #[arg(short, long)]
        component: Option<String>,

        /// Temperature threshold in Celsius
        #[arg(short, long, default_value = "85")]
        threshold: f64,

        /// Also alert on thermal throttling
        #[arg(long)]
        on_throttle: bool,

        /// Check interval in seconds
        #[arg(short, long, default_value = "5")]
        interval: u64,
    },

    /// Analyze power-temperature correlation
    #[command(name = "power-analysis")]
    PowerAnalysis {
        /// Duration for correlation analysis (e.g., 1h, 24h)
        #[arg(short, long, default_value = "1h")]
        duration: String,
    },

    /// Record a single temperature snapshot to history
    Record,
}

#[derive(Subcommand)]
enum ThrottleAction {
    /// Check current throttle status
    Check,
    /// Continuously watch for throttling
    Watch {
        /// Refresh interval in seconds
        #[arg(short, long, default_value = "1")]
        interval: u64,
    },
    /// Show throttle event history
    History {
        /// Duration to show
        #[arg(short, long, default_value = "24h")]
        duration: String,
    },
}

fn parse_unit(s: &str) -> TempUnit {
    match s.to_lowercase().as_str() {
        "f" | "fahrenheit" => TempUnit::Fahrenheit,
        _ => TempUnit::Celsius,
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Status {
            component,
            watch,
            interval,
            unit,
        } => cmd_status(component, watch, interval, parse_unit(&unit)),

        Commands::Fans { history, curve } => cmd_fans(history, curve),

        Commands::Throttle { action } => cmd_throttle(action),

        Commands::History {
            component,
            duration,
            output,
        } => cmd_history(component, duration, output),

        Commands::Sensors {
            active,
            sensor_type,
            unit,
        } => cmd_sensors(active, sensor_type, parse_unit(&unit)),

        Commands::Alert {
            component,
            threshold,
            on_throttle,
            interval,
        } => cmd_alert(component, threshold, on_throttle, interval),

        Commands::PowerAnalysis { duration } => cmd_power_analysis(duration),

        Commands::Record => cmd_record(),
    }
}

fn cmd_status(component: Option<String>, watch: bool, interval: u64, unit: TempUnit) -> Result<()> {
    if watch {
        let running = Arc::new(AtomicBool::new(true));
        let r = running.clone();
        ctrlc::set_handler(move || {
            r.store(false, Ordering::SeqCst);
        })?;

        println!("Monitoring temperatures (Ctrl+C to stop)...");
        println!();

        while running.load(Ordering::SeqCst) {
            // Clear screen for watch mode
            print!("\x1B[2J\x1B[1;1H");

            show_status(&component, &unit)?;

            // Also record to history
            if let Err(e) = record_snapshot() {
                eprintln!("Warning: failed to record history: {}", e);
            }

            for _ in 0..interval * 10 {
                if !running.load(Ordering::SeqCst) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }

        println!("\nMonitoring stopped.");
    } else {
        show_status(&component, &unit)?;

        // Record snapshot
        if let Err(e) = record_snapshot() {
            eprintln!("Warning: failed to record history: {}", e);
        }
    }

    Ok(())
}

fn show_status(component: &Option<String>, unit: &TempUnit) -> Result<()> {
    let readings = if let Some(ref comp) = component {
        smc::ThermalBackend::read_sensors_by_component(comp)?
    } else {
        smc::ThermalBackend::read_all_sensors()?
    };

    let fan_data = fans::FanMonitor::read_fans()?;
    let throttle_status = throttle::ThrottleDetector::check()?;

    display::print_status(&readings, &fan_data, &throttle_status, unit);
    Ok(())
}

fn record_snapshot() -> Result<()> {
    let readings = smc::ThermalBackend::read_all_sensors()?;
    if readings.is_empty() {
        return Ok(());
    }

    let store = history::HistoryStore::open()?;
    let batch: Vec<(String, f64, Option<f64>)> = readings
        .iter()
        .map(|r| (r.name.clone(), r.temperature, None))
        .collect();
    store.record_batch(&batch)?;
    Ok(())
}

fn cmd_fans(show_history: bool, show_curve: bool) -> Result<()> {
    if show_curve {
        display::print_fan_curve();
        return Ok(());
    }

    let fan_data = fans::FanMonitor::read_fans()?;
    display::print_fans(&fan_data);

    if show_history {
        println!();
        println!("Fan speed history requires continuous monitoring.");
        println!("Use: tempctl status --watch to record data.");
    }

    Ok(())
}

fn cmd_throttle(action: ThrottleAction) -> Result<()> {
    match action {
        ThrottleAction::Check => {
            let status = throttle::ThrottleDetector::check()?;
            display::print_throttle_status(&status);
        }

        ThrottleAction::Watch { interval } => {
            let running = Arc::new(AtomicBool::new(true));
            let r = running.clone();
            ctrlc::set_handler(move || {
                r.store(false, Ordering::SeqCst);
            })?;

            println!("Watching for throttling (Ctrl+C to stop)...");

            while running.load(Ordering::SeqCst) {
                print!("\x1B[2J\x1B[1;1H");

                let status = throttle::ThrottleDetector::check()?;
                display::print_throttle_status(&status);

                println!();
                let cpu_usage = throttle::ThrottleDetector::get_cpu_usage();
                println!("  CPU Usage: {:.1}%", cpu_usage);
                println!();
                println!("  Press Ctrl+C to stop watching.");

                for _ in 0..interval * 10 {
                    if !running.load(Ordering::SeqCst) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            }
        }

        ThrottleAction::History { duration } => {
            let duration_secs = history::parse_duration(&duration)?;
            let store = history::HistoryStore::open()?;
            let stats = store.get_stats(duration_secs, Some("cpu"))?;

            println!("Throttle History (last {}):", duration);
            println!();
            if stats.count == 0 {
                println!("  No historical data found for this period.");
                println!("  Use 'tempctl status --watch' to start recording.");
            } else {
                println!("  Data points: {}", stats.count);
                println!("  Average CPU temp: {:.1}°C", stats.average);
                println!("  Peak CPU temp: {:.1}°C", stats.peak);
                println!("  Min CPU temp: {:.1}°C", stats.min);
                if stats.peak >= 90.0 {
                    println!();
                    println!(
                        "  Warning: Peak temperature of {:.1}°C suggests throttling may have occurred.",
                        stats.peak
                    );
                }
            }
        }
    }

    Ok(())
}

fn cmd_history(component: Option<String>, duration: String, output: Option<String>) -> Result<()> {
    let duration_secs = history::parse_duration(&duration)?;
    let store = history::HistoryStore::open()?;

    if let Some(ref output_path) = output {
        let count = store.export_csv(duration_secs, component.as_deref(), output_path)?;
        println!("Exported {} records to {}", count, output_path);
        return Ok(());
    }

    let records = store.query(duration_secs, component.as_deref())?;
    let unit = TempUnit::Celsius;
    display::print_history_chart(&records, &unit);

    Ok(())
}

fn cmd_sensors(active: bool, sensor_type: Option<String>, unit: TempUnit) -> Result<()> {
    let readings = if let Some(ref st) = sensor_type {
        sensors::SensorManager::list_by_type(st)?
    } else if active {
        sensors::SensorManager::list_active()?
    } else {
        sensors::SensorManager::list_all()?
    };

    display::print_sensors(&readings, &unit);
    Ok(())
}

fn cmd_alert(
    component: Option<String>,
    threshold: f64,
    on_throttle: bool,
    interval: u64,
) -> Result<()> {
    let config = alert::AlertConfig {
        component,
        threshold,
        on_throttle,
        interval_secs: interval,
    };

    println!("Alert Configuration:");
    println!(
        "  Component: {}",
        config.component.as_deref().unwrap_or("all")
    );
    println!("  Threshold: {:.0}°C", config.threshold);
    println!("  On throttle: {}", config.on_throttle);
    println!();

    let daemon = alert::AlertDaemon::new(config);
    daemon.run()?;

    Ok(())
}

fn cmd_power_analysis(duration: String) -> Result<()> {
    let readings = smc::ThermalBackend::read_all_sensors()?;
    let duration_secs = history::parse_duration(&duration)?;
    let store = history::HistoryStore::open()?;
    let records = store.query(duration_secs, None)?;

    display::print_power_analysis(&readings, &records);
    Ok(())
}

fn cmd_record() -> Result<()> {
    match record_snapshot() {
        Ok(()) => {
            let readings = smc::ThermalBackend::read_all_sensors()?;
            println!("Recorded {} sensor readings to history.", readings.len());
        }
        Err(e) => {
            eprintln!("Failed to record snapshot: {}", e);
        }
    }
    Ok(())
}
