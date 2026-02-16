use std::process::Command;

fn tempctl_cmd() -> Command {
    Command::new(env!("CARGO_BIN_EXE_tempctl"))
}

#[test]
fn test_help_output() {
    let output = tempctl_cmd().arg("--help").output().expect("failed to run");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("tempctl"));
    assert!(stdout.contains("status"));
    assert!(stdout.contains("fans"));
    assert!(stdout.contains("throttle"));
    assert!(stdout.contains("history"));
    assert!(stdout.contains("sensors"));
    assert!(stdout.contains("alert"));
    assert!(stdout.contains("power-analysis"));
}

#[test]
fn test_version() {
    let output = tempctl_cmd()
        .arg("--version")
        .output()
        .expect("failed to run");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("tempctl"));
}

#[test]
fn test_status_command() {
    let output = tempctl_cmd()
        .arg("status")
        .output()
        .expect("failed to run");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("THERMAL STATUS"));
}

#[test]
fn test_status_with_unit_fahrenheit() {
    let output = tempctl_cmd()
        .args(["status", "--unit", "fahrenheit"])
        .output()
        .expect("failed to run");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("THERMAL STATUS"));
}

#[test]
fn test_status_with_component() {
    let output = tempctl_cmd()
        .args(["status", "--component", "cpu"])
        .output()
        .expect("failed to run");
    assert!(output.status.success());
}

#[test]
fn test_fans_command() {
    let output = tempctl_cmd()
        .arg("fans")
        .output()
        .expect("failed to run");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Fan Status"));
}

#[test]
fn test_fans_curve() {
    let output = tempctl_cmd()
        .args(["fans", "--curve"])
        .output()
        .expect("failed to run");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Fan Curve"));
    assert!(stdout.contains("idle"));
    assert!(stdout.contains("max"));
}

#[test]
fn test_throttle_check() {
    let output = tempctl_cmd()
        .args(["throttle", "check"])
        .output()
        .expect("failed to run");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Throttling Analysis"));
    assert!(stdout.contains("CPU Frequency"));
}

#[test]
fn test_throttle_history() {
    let output = tempctl_cmd()
        .args(["throttle", "history", "--duration", "1h"])
        .output()
        .expect("failed to run");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Throttle History"));
}

#[test]
fn test_sensors_command() {
    let output = tempctl_cmd()
        .arg("sensors")
        .output()
        .expect("failed to run");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Thermal Sensors") || stdout.contains("No thermal sensors")
    );
}

#[test]
fn test_sensors_active() {
    let output = tempctl_cmd()
        .args(["sensors", "--active"])
        .output()
        .expect("failed to run");
    assert!(output.status.success());
}

#[test]
fn test_sensors_by_type() {
    let output = tempctl_cmd()
        .args(["sensors", "--type", "cpu"])
        .output()
        .expect("failed to run");
    assert!(output.status.success());
}

#[test]
fn test_history_command() {
    let output = tempctl_cmd()
        .args(["history", "--duration", "1h"])
        .output()
        .expect("failed to run");
    assert!(output.status.success());
}

#[test]
fn test_history_export_csv() {
    let tmp_path = "/tmp/tempctl_test_export.csv";
    let output = tempctl_cmd()
        .args(["history", "--duration", "1h", "--output", tmp_path])
        .output()
        .expect("failed to run");
    assert!(output.status.success());
    // Clean up
    let _ = std::fs::remove_file(tmp_path);
}

#[test]
fn test_record_command() {
    let output = tempctl_cmd()
        .arg("record")
        .output()
        .expect("failed to run");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Recorded"));
}

#[test]
fn test_power_analysis() {
    let output = tempctl_cmd()
        .args(["power-analysis", "--duration", "1h"])
        .output()
        .expect("failed to run");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Power-Temperature Analysis"));
}

#[test]
fn test_invalid_command() {
    let output = tempctl_cmd()
        .arg("nonexistent")
        .output()
        .expect("failed to run");
    assert!(!output.status.success());
}

#[test]
fn test_status_help() {
    let output = tempctl_cmd()
        .args(["status", "--help"])
        .output()
        .expect("failed to run");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("--component"));
    assert!(stdout.contains("--watch"));
    assert!(stdout.contains("--unit"));
}

#[test]
fn test_alert_help() {
    let output = tempctl_cmd()
        .args(["alert", "--help"])
        .output()
        .expect("failed to run");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("--threshold"));
    assert!(stdout.contains("--component"));
}
