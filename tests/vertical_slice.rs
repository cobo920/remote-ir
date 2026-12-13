use std::path::PathBuf;

use remote_ir::{InputValue, ProfileBundle, format_hex, load_values, render_operation};

fn manifest_path(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative)
}

fn a75c3787() -> ProfileBundle {
    ProfileBundle::load(manifest_path("profiles/panasonic-a75c3787")).unwrap()
}

fn cool_26_values() -> remote_ir::ValueMap {
    load_values(&manifest_path("states/a75c3787-cool-26.toml")).unwrap()
}

#[test]
fn cool_26_matches_the_captured_frame_and_normalized_waveform() {
    let result = render_operation(&a75c3787(), "set-state", &cool_26_values()).unwrap();
    let frame = result.frame.unwrap();
    assert_eq!(
        format_hex(&frame),
        "02 20 E0 04 00 00 00 06 02 20 E0 04 00 39 34 80 A1 0A 00 0E E0 40 00 86 00 8C DE"
    );
    let signal = &result.plan.emissions[0].signal;
    assert_eq!(signal.frequency_hz, 36_700);
    assert_eq!(signal.pulses.len(), 220);
    assert_eq!(
        (signal.pulses[0].mark_us, signal.pulses[0].space_us),
        (3_542, 1_662)
    );
    assert_eq!(
        (signal.pulses[65].mark_us, signal.pulses[65].space_us),
        (436, 10_027)
    );
    assert_eq!(
        (signal.pulses[66].mark_us, signal.pulses[66].space_us),
        (3_542, 1_662)
    );
    assert_eq!(
        (signal.pulses[219].mark_us, signal.pulses[219].space_us),
        (436, 209_619)
    );
}

#[test]
fn heat_20_matches_the_repeatedly_decoded_frame() {
    let values = load_values(&manifest_path("states/a75c3787-heat-20.toml")).unwrap();
    let result = render_operation(&a75c3787(), "set-state", &values).unwrap();
    assert_eq!(
        format_hex(result.frame.as_ref().unwrap()),
        "02 20 E0 04 00 00 00 06 02 20 E0 04 00 49 28 80 A5 09 00 0E E0 00 00 86 00 8C A5"
    );
}

#[test]
fn all_measured_mode_templates_generate_the_documented_frames() {
    let bundle = a75c3787();
    let cases = [
        (
            "auto",
            27,
            "auto",
            "swing",
            "swing",
            "02 20 E0 04 00 00 00 06 02 20 E0 04 00 09 36 80 AF 0D 00 0E E0 40 00 86 00 8C C1",
        ),
        (
            "dry",
            26,
            "auto",
            "highest",
            "left",
            "02 20 E0 04 00 00 00 06 02 20 E0 04 00 29 34 80 A1 0A 00 0E E0 40 00 86 00 8C CE",
        ),
        (
            "dry-weak",
            26,
            "auto",
            "highest",
            "left",
            "02 20 E0 04 00 00 00 06 02 20 E0 04 00 29 34 7F A1 0A 00 0E E0 40 00 86 00 8C CD",
        ),
    ];
    for (mode, temperature, fan, vertical, horizontal, expected) in cases {
        let mut values = cool_26_values();
        values.insert("mode".into(), InputValue::String(mode.into()));
        values.insert("temperature".into(), InputValue::Integer(temperature));
        values.insert("fan".into(), InputValue::String(fan.into()));
        values.insert("swing_vertical".into(), InputValue::String(vertical.into()));
        values.insert(
            "swing_horizontal".into(),
            InputValue::String(horizontal.into()),
        );
        let result = render_operation(&bundle, "set-state", &values).unwrap();
        assert_eq!(
            format_hex(result.frame.as_ref().unwrap()),
            expected,
            "{mode}"
        );
    }
}

#[test]
fn power_off_changes_only_the_power_bit_and_checksum() {
    let mut values = cool_26_values();
    values.insert("power".into(), InputValue::String("off".into()));
    let result = render_operation(&a75c3787(), "set-state", &values).unwrap();
    let frame = result.frame.unwrap();
    assert_eq!(frame[13], 0x38);
    assert_eq!(frame[26], 0xDD);
}

#[test]
fn powerful_turns_econavi_off_with_a_visible_adjustment() {
    let mut values = cool_26_values();
    values.insert("powerful".into(), InputValue::Boolean(true));
    let result = render_operation(&a75c3787(), "set-state", &values).unwrap();
    let frame = result.frame.unwrap();
    assert_eq!(result.adjustments.len(), 1);
    assert_eq!(result.adjustments[0].parameter, "econavi");
    assert_eq!(frame[21], 0x41);
    assert_eq!(frame[25], 0x0C);
    assert_eq!(frame[26], 0x5F);
}

#[test]
fn powerful_is_rejected_in_dry_weak_mode() {
    let mut values = cool_26_values();
    values.insert("mode".into(), InputValue::String("dry-weak".into()));
    values.insert("powerful".into(), InputValue::Boolean(true));
    let error = render_operation(&a75c3787(), "set-state", &values).unwrap_err();
    assert!(error.to_string().contains("冷房・暖房時だけ"));
}

#[test]
fn fixed_timing_command_does_not_require_an_aircon_state_model() {
    let bundle = ProfileBundle::load(manifest_path("tests/fixtures/fixed-tv")).unwrap();
    let result = render_operation(&bundle, "volume-up", &Default::default()).unwrap();
    assert!(result.frame.is_none());
    let signal = result.only_signal().unwrap();
    assert_eq!(signal.frequency_hz, 38_000);
    assert_eq!(signal.pulses.len(), 3);
}

#[test]
fn every_bundled_a75c3787_state_matches_its_expected_frame() {
    let cases = [
        (
            "states/a75c3787-auto-27.toml",
            "02 20 E0 04 00 00 00 06 02 20 E0 04 00 09 36 80 AF 0D 00 0E E0 40 00 86 00 8C C1",
        ),
        (
            "states/a75c3787-cool-26.toml",
            "02 20 E0 04 00 00 00 06 02 20 E0 04 00 39 34 80 A1 0A 00 0E E0 40 00 86 00 8C DE",
        ),
        (
            "states/a75c3787-cool-26-vertical-high.toml",
            "02 20 E0 04 00 00 00 06 02 20 E0 04 00 39 34 80 A2 0A 00 0E E0 40 00 86 00 8C DF",
        ),
        (
            "states/a75c3787-cool-26-vertical-high-fan-quiet.toml",
            "02 20 E0 04 00 00 00 06 02 20 E0 04 00 39 34 80 32 0A 00 0E E0 60 00 86 00 8C 8F",
        ),
        (
            "states/a75c3787-cool-26-vertical-high-fan-manual-1.toml",
            "02 20 E0 04 00 00 00 06 02 20 E0 04 00 39 34 80 32 0A 00 0E E0 40 00 86 00 8C 6F",
        ),
        (
            "states/a75c3787-cool-26-vertical-high-fan-manual-2.toml",
            "02 20 E0 04 00 00 00 06 02 20 E0 04 00 39 34 80 42 0A 00 0E E0 40 00 86 00 8C 7F",
        ),
        (
            "states/a75c3787-cool-26-vertical-high-fan-manual-3.toml",
            "02 20 E0 04 00 00 00 06 02 20 E0 04 00 39 34 80 52 0A 00 0E E0 40 00 86 00 8C 8F",
        ),
        (
            "states/a75c3787-cool-26-vertical-high-fan-manual-4.toml",
            "02 20 E0 04 00 00 00 06 02 20 E0 04 00 39 34 80 72 0A 00 0E E0 40 00 86 00 8C AF",
        ),
        (
            "states/a75c3787-heat-20.toml",
            "02 20 E0 04 00 00 00 06 02 20 E0 04 00 49 28 80 A5 09 00 0E E0 00 00 86 00 8C A5",
        ),
        (
            "states/a75c3787-dry-26.toml",
            "02 20 E0 04 00 00 00 06 02 20 E0 04 00 29 34 80 A1 0A 00 0E E0 40 00 86 00 8C CE",
        ),
        (
            "states/a75c3787-dry-weak-26.toml",
            "02 20 E0 04 00 00 00 06 02 20 E0 04 00 29 34 7F A1 0A 00 0E E0 40 00 86 00 8C CD",
        ),
        (
            "states/a75c3787-cool-26-off.toml",
            "02 20 E0 04 00 00 00 06 02 20 E0 04 00 38 34 80 A1 0A 00 0E E0 40 00 86 00 8C DD",
        ),
        (
            "states/a75c3787-cool-26-powerful.toml",
            "02 20 E0 04 00 00 00 06 02 20 E0 04 00 39 34 80 A1 0A 00 0E E0 41 00 86 00 0C 5F",
        ),
    ];
    let bundle = a75c3787();
    for (path, expected) in cases {
        let values = load_values(&manifest_path(path)).unwrap();
        let result = render_operation(&bundle, "set-state", &values).unwrap();
        assert_eq!(
            format_hex(result.frame.as_ref().unwrap()),
            expected,
            "{path}"
        );
        assert_eq!(result.only_signal().unwrap().pulses.len(), 220, "{path}");
    }
}
