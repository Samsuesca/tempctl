# tempctl

> CPU/GPU temperature and thermal management CLI for macOS

![macOS](https://img.shields.io/badge/macOS-Apple_Silicon-blue)
![Rust](https://img.shields.io/badge/Rust-1.70+-orange)
![License](https://img.shields.io/badge/license-MIT-green)

**tempctl** is a command-line tool for monitoring system temperatures, fan speeds, and thermal throttling on macOS (Apple Silicon & Intel).

---

## Features

- **Temperature Monitoring**: CPU, GPU, battery, and sensor temperatures
- **Fan Control**: Fan speeds and RPM monitoring
- **Throttling Detection**: Identify thermal throttling events
- **Thermal History**: Temperature trends over time
- **Alerts**: Notifications when temperatures exceed thresholds
- **Power Analysis**: Correlation between temperature and power draw
- **Sensor Listing**: All available thermal sensors

---

## Installation

```bash
git clone https://github.com/Samsuesca/tempctl.git
cd tempctl
cargo build --release
cargo install --path .
```

---

## Usage

### Current Temperature Status

```bash
# Show all temperatures
tempctl status

# Specific component
tempctl status --component cpu

# Continuous monitoring
tempctl status --watch --interval 2

# Show in Celsius or Fahrenheit
tempctl status --unit fahrenheit
```

**Output:**
```
┌─────────────────────────────────────────────────────────┐
│                  THERMAL STATUS                         │
├─────────────────────────────────────────────────────────┤
│ CPU (M3 Performance):    62°C  ⚠️  Warm                 │
│ CPU (Efficiency):        45°C  ✅  Normal                │
│ GPU:                     58°C  ✅  Normal                │
│ Battery:                 32°C  ✅  Normal                │
│ Mainboard:               41°C  ✅  Normal                │
│                                                          │
│ Fans:                    2,400 RPM (40%)                 │
│ Power Draw:              15.2 W                          │
│                                                          │
│ Throttling:              ⚠️  Active (last 30s)           │
│ Thermal Pressure:        Moderate                        │
└─────────────────────────────────────────────────────────┘
```

### Fan Status

```bash
# Fan information
tempctl fans

# Fan speed history
tempctl fans --history

# Show fan curve
tempctl fans --curve
```

**Output:**
```
Fan Status:

┌────────────┬─────────┬─────────┬─────────┐
│ Fan        │ RPM     │ Max RPM │ Speed   │
├────────────┼─────────┼─────────┼─────────┤
│ Left Fan   │ 2,400   │ 6,000   │ 40%     │
│ Right Fan  │ 2,350   │ 6,000   │ 39%     │
└────────────┴─────────┴─────────┴─────────┘

Fan Mode: Automatic (controlled by macOS)
Noise Level: Quiet

Fan Curve (Temperature → Speed):
  0°C ──────────────── 20% (idle)
 40°C ───────────── 30%
 60°C ────────── 50%
 70°C ──────── 70%
 80°C ─────── 85%
 95°C ────── 100% (max)
```

### Throttling Detection

```bash
# Check for thermal throttling
tempctl throttle check

# Continuous throttle monitoring
tempctl throttle watch

# Show throttle events history
tempctl throttle history
```

**Output:**
```
Throttling Analysis:

Current Status:   ⚠️  THROTTLING ACTIVE
CPU Frequency:    2,400 MHz (reduced from 3,200 MHz)
Performance:      ~75% of maximum

Recent Throttle Events:
┌─────────────────────┬──────────┬────────────┬──────────┐
│ Time                │ Duration │ Max Temp   │ Cause    │
├─────────────────────┼──────────┼────────────┼──────────┤
│ 2026-02-15 14:32:15 │ 45s      │ 95°C       │ CPU heat │
│ 2026-02-15 13:18:22 │ 2m 15s   │ 98°C       │ GPU heat │
│ 2026-02-15 11:05:10 │ 1m 30s   │ 92°C       │ CPU heat │
└─────────────────────┴──────────┴────────────┴──────────┘

⚠️  Throttling detected during:
  - Rust compilation (cargo build)
  - Docker container builds
  - Video rendering

💡 Suggestions:
  - Close background apps during intensive tasks
  - Ensure proper ventilation
  - Consider external cooling pad
```

### Temperature History

```bash
# Temperature over time
tempctl history --duration 1h

# Show specific component
tempctl history --component cpu --duration 24h

# Export to CSV
tempctl history --duration 7d --output temp_log.csv
```

**Output:**
```
CPU Temperature (Last 1 Hour):

 100°C│                      ▄▄
      │                    ▄▄██
  80°C│         ▄▄       ▄▄████
      │       ▄▄██▄    ▄██████
  60°C│     ▄██████▄▄▄████████
      │   ▄████████████████████
  40°C│▄▄██████████████████████
      │████████████████████████
  20°C└────────────────────────
      13:00   13:30   14:00   14:30

Average: 58°C | Peak: 95°C | Min: 42°C

🔥 High temperature periods:
  13:15-13:45: cargo build --release (avg 78°C)
  14:20-14:30: Docker build (avg 85°C)
```

### Sensor Listing

```bash
# List all thermal sensors
tempctl sensors

# Show only active sensors
tempctl sensors --active

# Filter by type
tempctl sensors --type cpu
```

**Output:**
```
Available Thermal Sensors:

┌─────────────────────────────┬────────────┬─────────────┐
│ Sensor Name                 │ Current    │ Type        │
├─────────────────────────────┼────────────┼─────────────┤
│ CPU Performance Core 1      │ 62°C       │ CPU         │
│ CPU Performance Core 2      │ 64°C       │ CPU         │
│ CPU Efficiency Core 1       │ 45°C       │ CPU         │
│ CPU Efficiency Core 2       │ 43°C       │ CPU         │
│ GPU Core                    │ 58°C       │ GPU         │
│ Battery                     │ 32°C       │ Battery     │
│ Mainboard                   │ 41°C       │ System      │
│ Memory                      │ 38°C       │ System      │
│ SSD Controller              │ 35°C       │ Storage     │
│ Thunderbolt Left            │ 29°C       │ I/O         │
│ Thunderbolt Right           │ 28°C       │ I/O         │
└─────────────────────────────┴────────────┴─────────────┘

Total sensors: 11
```

### Temperature Alerts

```bash
# Alert when CPU exceeds threshold
tempctl alert --component cpu --threshold 85

# Alert on throttling
tempctl alert --on-throttle

# Run in background
tempctl alert --component cpu --threshold 85 --daemon
```

**Output:**
```
🚨 Alert Configuration

CPU Alert:       ✅ Enabled (threshold: 85°C)
Throttle Alert:  ✅ Enabled

Running in background (PID: 12345)
Logs: ~/.tempctl/alerts.log

Test notification sent!
```

### Power-Temperature Correlation

```bash
# Analyze power vs temperature
tempctl power-analysis

# Show correlation for specific workload
tempctl power-analysis --duration 1h
```

**Output:**
```
Power-Temperature Analysis:

Current:
  Power Draw:      15.2 W
  CPU Temp:        62°C
  GPU Temp:        58°C

Correlation (last 1 hour):
  Power ↔ CPU Temp:   r = 0.89 (strong)
  Power ↔ GPU Temp:   r = 0.76 (moderate)

Power vs CPU Temperature:
 20W │          ●●
     │        ●●●●
 15W │      ●●●●●●
     │    ●●●●●●●●
 10W │  ●●●●●●●●●●
     │●●●●●●●●●●●●
  5W └────────────────
     40° 50° 60° 70° 80°

💡 At 15W power draw, expect CPU temp ~62°C
```

---

## Command Reference

| Command | Description | Options |
|---------|-------------|---------|
| `status` | Current temperatures | `--component`, `--watch`, `--unit` |
| `fans` | Fan status | `--history`, `--curve` |
| `throttle` | Throttling detection | `check`, `watch`, `history` |
| `history` | Temperature history | `--component`, `--duration`, `--output` |
| `sensors` | List sensors | `--active`, `--type` |
| `alert` | Temperature alerts | `--component`, `--threshold`, `--daemon` |
| `power-analysis` | Power-temp correlation | `--duration` |

---

## Use Cases

### Development Workloads

```bash
# Monitor temps during Rust compilation
tempctl status --watch --interval 1 &
cargo build --release

# Check for throttling after build
tempctl throttle check
```

### Long-Running Tasks

```bash
# Alert if temps get too high during overnight job
tempctl alert --component cpu --threshold 85 --daemon

# Run data processing
stata-mp -b do analysis.do

# Review temp history
tempctl history --duration 8h
```

### System Health Monitoring

```bash
# Daily temperature check
tempctl status --detailed

# Weekly report
tempctl history --duration 7d --output ~/temp_logs/week_$(date +%Y%m%d).csv
```

---

## Technical Stack

**Language**: Rust 2021 edition

**Dependencies**:
- `clap` - CLI parsing
- `smc` or `IOKit` bindings - SMC (System Management Controller) access
- `sysinfo` - System information
- `colored` - Terminal colors
- `tabled` - Table formatting
- `textplots` - ASCII charts
- `chrono` - Time handling
- `serde` / `serde_json` - Data serialization

---

## Architecture

```
src/
├── main.rs           # CLI entry point
├── smc.rs            # SMC (System Management Controller) interface
├── sensors.rs        # Sensor enumeration and reading
├── fans.rs           # Fan control and monitoring
├── throttle.rs       # Throttling detection
├── history.rs        # Historical data management
├── alert.rs          # Alert daemon
└── display.rs        # Formatted output
```

---

## Implementation Notes

### Accessing SMC Data on macOS

Use `IOKit` to access System Management Controller (SMC):

**Key SMC keys:**
- `TC0P` - CPU proximity temperature
- `TG0P` - GPU proximity temperature
- `TB0T` - Battery temperature
- `F0Ac` - Fan 0 actual speed (RPM)

Example Rust crates:
- `smc-rs` - SMC bindings
- Direct `IOKit` FFI

### Detecting Thermal Throttling

Monitor CPU frequency vs max frequency:
```bash
sysctl -n hw.cpufrequency
sysctl -n hw.cpufrequency_max
```

If `current < max` for extended period → throttling.

### Historical Data Storage

Store temperature snapshots in SQLite:
```
~/.tempctl/history.db
```

Schema:
```sql
CREATE TABLE readings (
  timestamp INTEGER,
  sensor_name TEXT,
  temperature REAL,
  power_draw REAL
);
```

---

## Platform Support

| Platform | Support |
|----------|---------|
| macOS (Apple Silicon) | ✅ Full support |
| macOS (Intel) | ✅ Full support |
| Linux | ⚠️ Partial (lm-sensors) |
| Windows | ❌ Not supported |

---

## Roadmap

- [ ] Linux support (lm-sensors integration)
- [ ] Thermal throttling predictions (ML)
- [ ] Fan curve customization (if safe)
- [ ] Integration with macOS notifications
- [ ] Comparative analysis (temps vs other M-series Macs)
- [ ] Stress test mode

---

## License

MIT License

---

## Author

**Angel Samuel Suesca Ríos**
suescapsam@gmail.com

---

**Perfect for**: Monitoring thermal performance during intensive tasks, identifying thermal throttling, system health tracking.
