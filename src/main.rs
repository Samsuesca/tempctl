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
    author = "Angel Samuel Suesca Ríos <suescapsam@gmail.com>",
    after_help = "\x1b[1;36mCommon workflows:\x1b[0m
  Quick status:         tempctl status
  Live monitoring:      tempctl status --watch -i 2
  During compilation:   tempctl status --watch &
  Check throttling:     tempctl throttle check
  View history:         tempctl history --duration 1h
  Temperature alerts:   tempctl alert --threshold 85
  List all sensors:     tempctl sensors
  Export data:          tempctl history --output temps.csv
  Fan curve:            tempctl fans --curve"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Show current temperature status
    #[command(long_about = "Show current temperature status for all or specific components.\n\
        Displays CPU, GPU, battery, and storage temperatures along with fan\n\
        speeds and thermal throttling state. In watch mode, the display\n\
        refreshes automatically and records data points to the history database.\n\n\
        Examples:\n\
        \x20 tempctl status                        Show all sensor temps\n\
        \x20 tempctl status -c cpu                  Show only CPU sensors\n\
        \x20 tempctl status --watch -i 2            Live refresh every 2s\n\
        \x20 tempctl status --watch -i 5 -u f       Watch in Fahrenheit, 5s interval\n\
        \x20 tempctl status -c gpu --watch           Monitor GPU temps live")]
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
    #[command(long_about = "Show fan status and information including current RPM, max RPM,\n\
        and speed percentage. Can also display the fan speed curve that maps\n\
        temperature thresholds to fan speed targets.\n\n\
        Examples:\n\
        \x20 tempctl fans                          Show current fan speeds\n\
        \x20 tempctl fans --curve                   Show temperature-to-speed curve\n\
        \x20 tempctl fans --history                 Show fan speed history note")]
    Fans {
        /// Show fan speed history
        #[arg(long)]
        history: bool,

        /// Show fan curve
        #[arg(long)]
        curve: bool,
    },

    /// Detect and monitor thermal throttling
    #[command(long_about = "Detect and monitor thermal throttling on your system.\n\
        Reports current CPU frequency, performance percentage relative to\n\
        maximum, and thermal pressure level. Supports one-shot checks,\n\
        continuous watch mode, and historical analysis.\n\n\
        Examples:\n\
        \x20 tempctl throttle check                One-shot throttle check\n\
        \x20 tempctl throttle watch -i 1            Watch throttling every 1s\n\
        \x20 tempctl throttle history -d 24h        Throttle events last 24 hours")]
    Throttle {
        #[command(subcommand)]
        action: ThrottleAction,
    },

    /// View temperature history
    #[command(long_about = "View temperature history stored in the local SQLite database.\n\
        Data is recorded automatically when running 'tempctl status' or\n\
        'tempctl record'. Supports chart visualization in the terminal\n\
        and CSV export for external analysis tools.\n\n\
        Examples:\n\
        \x20 tempctl history                       Last 1 hour chart (default)\n\
        \x20 tempctl history -d 30m                 Last 30 minutes\n\
        \x20 tempctl history -d 24h -c cpu          CPU temps over 24 hours\n\
        \x20 tempctl history --output temps.csv     Export all data to CSV\n\
        \x20 tempctl history -d 7d -o weekly.csv    Export last 7 days")]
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
    #[command(long_about = "List all available thermal sensors on the system.\n\
        Displays sensor name, current temperature, and sensor type.\n\
        Use filters to narrow down to active sensors or specific types.\n\n\
        Examples:\n\
        \x20 tempctl sensors                       List all sensors\n\
        \x20 tempctl sensors --active               Only sensors with temp > 0\n\
        \x20 tempctl sensors -t cpu                  Only CPU-related sensors\n\
        \x20 tempctl sensors -t gpu -u f             GPU sensors in Fahrenheit\n\
        \x20 tempctl sensors --active -t battery     Active battery sensors")]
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
    #[command(long_about = "Set temperature alerts that trigger macOS notifications.\n\
        Runs as a foreground daemon that periodically checks sensor\n\
        temperatures against the configured threshold. Can also alert\n\
        when thermal throttling is detected.\n\n\
        Examples:\n\
        \x20 tempctl alert                          Alert at 85°C (default)\n\
        \x20 tempctl alert -t 90                     Alert at 90°C\n\
        \x20 tempctl alert -c cpu -t 80              CPU-only alert at 80°C\n\
        \x20 tempctl alert --on-throttle             Also alert on throttling\n\
        \x20 tempctl alert -t 75 -i 10               Check every 10 seconds")]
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
    #[command(name = "power-analysis", long_about = "Analyze the correlation between power draw and temperature.\n\
        Shows current sensor readings and computes statistical correlation\n\
        from historical data. Useful for identifying whether high temps\n\
        are driven by sustained workloads or poor cooling.\n\n\
        Examples:\n\
        \x20 tempctl power-analysis                 Analysis over last 1 hour\n\
        \x20 tempctl power-analysis -d 30m           Last 30 minutes\n\
        \x20 tempctl power-analysis -d 24h           Full day correlation")]
    PowerAnalysis {
        /// Duration for correlation analysis (e.g., 1h, 24h)
        #[arg(short, long, default_value = "1h")]
        duration: String,
    },

    /// Record a single temperature snapshot to history
    #[command(long_about = "Record a single temperature snapshot to the history database.\n\
        Captures the current reading from all sensors and stores it.\n\
        Useful for cron jobs or manual data collection without the\n\
        full status display overhead.\n\n\
        Examples:\n\
        \x20 tempctl record                         Record one snapshot\n\
        \x20 watch -n 60 tempctl record              Record every 60s via watch\n\
        \x20 crontab: */5 * * * * tempctl record     Record every 5 min via cron")]
    Record,
}

#[derive(Subcommand)]
enum ThrottleAction {
    /// Check current throttle status
    #[command(long_about = "Check current throttle status.\n\
        Reports CPU frequency, performance percentage, and thermal pressure level.\n\n\
        Examples:\n\
        \x20 tempctl throttle check")]
    Check,
    /// Continuously watch for throttling
    #[command(long_about = "Continuously watch for throttling with live refresh.\n\
        Displays CPU frequency, throttle state, and CPU usage in real time.\n\n\
        Examples:\n\
        \x20 tempctl throttle watch                 Watch every 1s (default)\n\
        \x20 tempctl throttle watch -i 5             Watch every 5 seconds")]
    Watch {
        /// Refresh interval in seconds
        #[arg(short, long, default_value = "1")]
        interval: u64,
    },
    /// Show throttle event history
    #[command(long_about = "Show throttle event history from recorded data.\n\
        Analyzes historical CPU temperatures to identify periods where\n\
        throttling likely occurred.\n\n\
        Examples:\n\
        \x20 tempctl throttle history                Last 24 hours (default)\n\
        \x20 tempctl throttle history -d 1h          Last 1 hour")]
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
