use std::path::PathBuf;
use std::process::Command;

#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::time::{SystemTime, UNIX_EPOCH};

fn remote_ir() -> Command {
    Command::new(env!("CARGO_BIN_EXE_remote-ir"))
}

fn manifest_path(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative)
}

#[cfg(unix)]
fn fake_bto_ir() -> PathBuf {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "remote-ir-cli-fake-bto-ir-{}-{suffix}.sh",
        std::process::id()
    ));
    fs::write(
        &path,
        r#"#!/bin/sh
payload=$(tr -d '[:space:]')
case "$payload" in
  *'"format":"bto-ir-timings"'*'"frequency_hz":36700'*'"pulses_us"'*) ;;
  *) echo "invalid stdin" >&2; exit 9 ;;
esac
printf 'fake-bto-ir:%s\n' "$*"
"#,
    )
    .unwrap();
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_mode(0o700);
    fs::set_permissions(&path, permissions).unwrap();
    path
}

#[test]
fn validates_the_bundled_panasonic_profile() {
    let output = remote_ir()
        .args(["profile", "validate"])
        .arg(manifest_path("profiles/panasonic-a75c3787"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("panasonic.a75c3787: OK"));
}

#[test]
fn renders_bto_ir_timings_without_hardware() {
    let output = remote_ir()
        .arg("render")
        .arg("--profile")
        .arg(manifest_path("profiles/panasonic-a75c3787"))
        .arg("--state")
        .arg(manifest_path("states/a75c3787-cool-26.toml"))
        .arg("--inspect")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["format"], "bto-ir-timings");
    assert_eq!(document["frequency_hz"], 36_700);
    assert_eq!(document["pulses_us"].as_array().unwrap().len(), 220);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("bytes:     27"));
    assert!(stderr.contains("pulses:    220"));
}

#[test]
fn renders_the_same_signal_from_direct_state_values() {
    let from_file = remote_ir()
        .arg("render")
        .arg("--profile")
        .arg(manifest_path("profiles/panasonic-a75c3787"))
        .arg("--state")
        .arg(manifest_path("states/a75c3787-cool-26.toml"))
        .output()
        .unwrap();
    assert!(from_file.status.success());

    let direct = remote_ir()
        .arg("render")
        .arg("--profile")
        .arg(manifest_path("profiles/panasonic-a75c3787"))
        .args([
            "--set",
            "power=on",
            "--set",
            "mode=cool",
            "--set",
            "temperature=26",
            "--set",
            "fan=auto",
            "--set",
            "swing_vertical=highest",
            "--set",
            "swing_horizontal=left",
            "--set",
            "nanoe=true",
            "--set",
            "econavi=true",
            "--set",
            "ventilation=false",
            "--set",
            "powerful=false",
            "--inspect",
        ])
        .output()
        .unwrap();
    assert!(
        direct.status.success(),
        "{}",
        String::from_utf8_lossy(&direct.stderr)
    );
    assert_eq!(direct.stdout, from_file.stdout);
    let stderr = String::from_utf8_lossy(&direct.stderr);
    assert!(stderr.contains("state:"));
    assert!(stderr.contains("  mode = \"cool\""));
    assert!(stderr.contains("  temperature = 26"));
    assert!(stderr.contains("  nanoe = true"));
}

#[test]
fn direct_values_override_a_state_file_in_argument_order() {
    let expected = remote_ir()
        .arg("render")
        .arg("--profile")
        .arg(manifest_path("profiles/fujitsu-ar-rfl2j"))
        .args(["--operation", "set-state"])
        .arg("--state")
        .arg(manifest_path("states/ar-rfl2j-cool-24_5-auto.toml"))
        .output()
        .unwrap();
    assert!(expected.status.success());

    let overridden = remote_ir()
        .arg("render")
        .arg("--profile")
        .arg(manifest_path("profiles/fujitsu-ar-rfl2j"))
        .args(["--operation", "set-state"])
        .arg("--state")
        .arg(manifest_path("states/ar-rfl2j-cool-24-auto.toml"))
        .args(["--set", "temperature=30", "--set", "temperature=24.5"])
        .output()
        .unwrap();
    assert!(
        overridden.status.success(),
        "{}",
        String::from_utf8_lossy(&overridden.stderr)
    );
    assert_eq!(overridden.stdout, expected.stdout);
}

#[test]
fn direct_values_reject_malformed_unknown_and_wrongly_typed_assignments() {
    let cases = [
        ("temperature", "--set NAME=VALUE"),
        ("unknown=value", "未知のパラメーター`unknown`"),
        ("temperature=warm", "`temperature`は整数"),
        ("nanoe=yes", "`nanoe`は`true`または`false`"),
    ];
    for (assignment, expected) in cases {
        let output = remote_ir()
            .arg("render")
            .arg("--profile")
            .arg(manifest_path("profiles/panasonic-a75c3787"))
            .args(["--set", assignment])
            .output()
            .unwrap();
        assert!(!output.status.success(), "assignment: {assignment}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(expected),
            "assignment: {assignment}\nstderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[cfg(unix)]
#[test]
fn send_dry_run_passes_the_plan_to_the_configured_bto_ir_program() {
    let fake = fake_bto_ir();
    let output = remote_ir()
        .arg("send")
        .arg("--profile")
        .arg(manifest_path("profiles/panasonic-a75c3787"))
        .arg("--state")
        .arg(manifest_path("states/a75c3787-cool-26.toml"))
        .arg("--bto-ir")
        .arg(&fake)
        .args([
            "--device",
            "/dev/example-ir",
            "--repeat",
            "3",
            "--dry-run",
            "--bto-verbose",
            "--bto-verbose",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "fake-bto-ir:--device /dev/example-ir --verbose --verbose send timings --repeat 3 --dry-run\n"
    );
    fs::remove_file(fake).unwrap();
}

#[test]
fn send_requires_an_explicit_dry_run_or_execute_choice() {
    let output = remote_ir()
        .arg("send")
        .arg("--profile")
        .arg(manifest_path("profiles/panasonic-a75c3787"))
        .arg("--state")
        .arg(manifest_path("states/a75c3787-cool-26.toml"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("<--dry-run|--execute>"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[cfg(unix)]
#[test]
fn execute_is_explicit_and_always_reports_the_resolved_frame() {
    let fake = fake_bto_ir();
    let output = remote_ir()
        .arg("send")
        .arg("--profile")
        .arg(manifest_path("profiles/panasonic-a75c3787"))
        .arg("--state")
        .arg(manifest_path("states/a75c3787-cool-26-off.toml"))
        .arg("--bto-ir")
        .arg(&fake)
        .arg("--execute")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "fake-bto-ir:send timings --repeat 1\n"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("frame:"));
    assert!(stderr.contains("bytes:     27"));
    assert!(stderr.contains("pulses:    220"));
    fs::remove_file(fake).unwrap();
}
