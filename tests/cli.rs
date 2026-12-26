use std::process::Command;

#[test]
fn rejects_brightening_stages_before_opening_hardware() {
    let output = Command::new(env!("CARGO_BIN_EXE_idleddc"))
        .args(["run", "--bus", "2", "--steps", "60:20,120:40"])
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("XDG_RUNTIME_DIR")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("decreasing"));
}

#[test]
fn probe_refuses_a_missing_adapter() {
    let output = Command::new(env!("CARGO_BIN_EXE_idleddc"))
        .args(["probe", "--bus", "4294967295"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("i2c-4294967295"));
}

#[test]
fn dry_run_reports_a_missing_wayland_session() {
    let output = Command::new(env!("CARGO_BIN_EXE_idleddc"))
        .args(["run", "--dry-run"])
        .env_remove("WAYLAND_SOCKET")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("XDG_RUNTIME_DIR")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Wayland"));
}

#[test]
fn prevents_competing_daemons_on_one_bus() {
    let dir = std::env::temp_dir().join(format!("idleddc-test-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let lock = std::fs::File::create(dir.join("idleddc-2.lock")).unwrap();
    lock.try_lock().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_idleddc"))
        .args(["run", "--bus", "2", "--steps", "1:99"])
        .env("XDG_RUNTIME_DIR", &dir)
        .env_remove("WAYLAND_SOCKET")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("already running"));
}

#[test]
#[ignore = "requires an idle Wayland session with ext-idle-notify v2 and GNU timeout"]
fn real_wayland_idle_without_hardware() {
    let output = Command::new("timeout")
        .args([
            "--preserve-status",
            "--kill-after=2s",
            "5s",
            env!("CARGO_BIN_EXE_idleddc"),
            "run",
            "--dry-run",
            "--steps",
            "1:40,2:20,3:5",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output);
    let events = String::from_utf8_lossy(&output.stdout);
    assert!(
        events.contains("Would dim to 40%\nWould dim to 20%\nWould dim to 5%"),
        "{events}"
    );
}
