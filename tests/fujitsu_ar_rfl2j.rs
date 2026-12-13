use std::path::PathBuf;

use remote_ir::{ProfileBundle, format_hex, load_values, render_operation};

fn manifest_path(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative)
}

fn ar_rfl2j() -> ProfileBundle {
    ProfileBundle::load(manifest_path("profiles/fujitsu-ar-rfl2j")).unwrap()
}

#[test]
fn measured_full_states_match_the_decoded_frames() {
    let cases = [
        (
            "states/ar-rfl2j-cool-24-auto.toml",
            "14 63 00 10 10 FE 0B 41 81 01 00 00 00 00 00 12 02 29",
        ),
        (
            "states/ar-rfl2j-heat-20-auto.toml",
            "14 63 00 10 10 FE 0B 41 61 04 00 00 00 00 00 12 02 46",
        ),
        (
            "states/ar-rfl2j-dry-normal-28.toml",
            "14 63 00 10 10 FE 0B 41 A1 05 00 00 00 00 00 12 02 05",
        ),
        (
            "states/ar-rfl2j-dry-gentle-28.toml",
            "14 63 00 10 10 FE 0B 41 A1 05 00 00 00 00 00 12 06 01",
        ),
        (
            "states/ar-rfl2j-auto-standard.toml",
            "14 63 00 10 10 FE 0B 41 A1 00 00 00 00 00 00 12 06 06",
        ),
        (
            "states/ar-rfl2j-fan-auto.toml",
            "14 63 00 10 10 FE 0B 41 81 03 00 00 00 00 00 12 06 23",
        ),
        (
            "states/ar-rfl2j-fan-quiet.toml",
            "14 63 00 10 10 FE 0B 41 81 03 01 00 00 00 00 12 06 22",
        ),
    ];

    let bundle = ar_rfl2j();
    for (path, expected) in cases {
        let values = load_values(&manifest_path(path)).unwrap();
        let result = render_operation(&bundle, "set-state", &values).unwrap();
        assert_eq!(
            format_hex(result.frame.as_ref().unwrap()),
            expected,
            "{path}"
        );
        assert_eq!(result.only_signal().unwrap().frequency_hz, 38_000);
        assert_eq!(result.only_signal().unwrap().pulses.len(), 146);
    }
}

#[test]
fn half_degree_and_inferred_fields_keep_the_turn_on_bit_and_checksum_valid() {
    let cases = [
        (
            "states/ar-rfl2j-cool-24_5-auto.toml",
            "14 63 00 10 10 FE 0B 41 85 01 00 00 00 00 00 12 02 25",
        ),
        (
            "states/ar-rfl2j-fan-manual-4.toml",
            "14 63 00 10 10 FE 0B 41 81 03 08 00 00 00 00 12 06 1B",
        ),
        (
            "states/ar-rfl2j-fan-quiet-swing-vertical.toml",
            "14 63 00 10 10 FE 0B 41 81 03 11 00 00 00 00 12 06 12",
        ),
    ];

    let bundle = ar_rfl2j();
    for (path, expected) in cases {
        let values = load_values(&manifest_path(path)).unwrap();
        let result = render_operation(&bundle, "set-state", &values).unwrap();
        let frame = result.frame.as_ref().unwrap();
        assert_eq!(format_hex(frame), expected, "{path}");
        assert_eq!(
            frame[7..]
                .iter()
                .fold(0_u8, |sum, byte| sum.wrapping_add(*byte)),
            0,
            "{path}"
        );
    }
}

#[test]
fn measured_short_commands_use_encoded_data_and_match_the_remote() {
    let cases = [
        ("stop", "14 63 00 10 10 02 FD"),
        ("vertical-step", "14 63 00 10 10 6C 93"),
        ("horizontal-step", "14 63 00 10 10 79 86"),
        ("powerful-toggle", "14 63 00 10 10 39 C6"),
        ("energy-saving-fan-on", "14 63 00 10 10 50 AF"),
        ("energy-saving-fan-off", "14 63 00 10 10 51 AE"),
        ("query-room-outdoor-temperature", "14 63 00 10 10 3D C2"),
    ];

    let bundle = ar_rfl2j();
    for (operation, expected) in cases {
        let result = render_operation(&bundle, operation, &Default::default()).unwrap();
        assert_eq!(
            format_hex(result.frame.as_ref().unwrap()),
            expected,
            "{operation}"
        );
        let signal = result.only_signal().unwrap();
        assert_eq!(signal.frequency_hz, 38_000);
        assert_eq!(signal.pulses.len(), 58);
        assert_eq!(
            (signal.pulses[0].mark_us, signal.pulses[0].space_us),
            (3_342, 1_605)
        );
        assert_eq!(
            (signal.pulses[57].mark_us, signal.pulses[57].space_us),
            (447, 202_447)
        );
    }
}

#[test]
fn measured_persistent_settings_match_full_state_frames() {
    let cases = [
        (
            "set-settings",
            "states/ar-rfl2j-settings-internal-clean-on.toml",
            "14 63 00 10 10 FE 0B 41 A0 01 00 00 00 00 00 12 03 09",
        ),
        (
            "set-settings",
            "states/ar-rfl2j-settings-current-cut-on.toml",
            "14 63 00 10 10 FE 0B 41 A0 01 00 00 00 00 00 13 02 09",
        ),
        (
            "set-settings",
            "states/ar-rfl2j-settings-voice-off.toml",
            "14 63 00 10 10 FE 0B 41 80 00 00 00 00 00 00 12 00 2D",
        ),
        (
            "cancel-timer",
            "states/ar-rfl2j-settings-default.toml",
            "14 63 00 10 10 FE 0B 41 80 00 00 00 00 00 00 12 02 2B",
        ),
        (
            "set-daily-comfort",
            "states/ar-rfl2j-daily-comfort-on.toml",
            "14 63 00 10 10 FE 0B 41 A0 01 40 00 00 00 00 12 32 9A",
        ),
        (
            "set-daily-comfort",
            "states/ar-rfl2j-daily-comfort-off.toml",
            "14 63 00 10 10 FE 0B 41 A0 01 00 00 00 00 00 12 02 0A",
        ),
    ];

    let bundle = ar_rfl2j();
    for (operation, path, expected) in cases {
        let values = load_values(&manifest_path(path)).unwrap();
        let result = render_operation(&bundle, operation, &values).unwrap();
        assert_eq!(
            format_hex(result.frame.as_ref().unwrap()),
            expected,
            "{path}"
        );
        assert_eq!(result.only_signal().unwrap().pulses.len(), 146);
    }
}

#[test]
fn measured_sleep_timers_match_supported_remote_durations() {
    let cases = [
        (
            "states/ar-rfl2j-sleep-30m-start.toml",
            "14 63 00 10 10 FE 0B 41 81 10 00 1E 08 00 00 92 02 74",
        ),
        (
            "states/ar-rfl2j-sleep-1h-running.toml",
            "14 63 00 10 10 FE 0B 41 80 10 00 3C 08 00 00 92 02 57",
        ),
        (
            "states/ar-rfl2j-sleep-3h-running.toml",
            "14 63 00 10 10 FE 0B 41 80 10 00 B4 08 00 00 92 02 DF",
        ),
        (
            "states/ar-rfl2j-sleep-9h-running.toml",
            "14 63 00 10 10 FE 0B 41 80 10 00 1C 0A 00 00 92 02 75",
        ),
    ];

    let bundle = ar_rfl2j();
    for (path, expected) in cases {
        let values = load_values(&manifest_path(path)).unwrap();
        let result = render_operation(&bundle, "set-sleep-timer", &values).unwrap();
        let frame = result.frame.as_ref().unwrap();
        assert_eq!(format_hex(frame), expected, "{path}");
        assert_eq!(
            frame[7..]
                .iter()
                .fold(0_u8, |sum, byte| sum.wrapping_add(*byte)),
            0
        );
    }
}

#[test]
fn measured_clock_timers_use_cross_byte_unsigned_bit_slices() {
    let cases = [
        (
            "states/ar-rfl2j-off-timer-60m.toml",
            "14 63 00 10 10 FE 0B 41 80 20 00 3C 08 00 00 12 02 C7",
        ),
        (
            "states/ar-rfl2j-on-timer-210m.toml",
            "14 63 00 10 10 FE 0B 41 80 30 00 00 20 8D 00 12 02 4E",
        ),
        (
            "states/ar-rfl2j-program-timer-off59-on209.toml",
            "14 63 00 10 10 FE 0B 41 80 40 00 3B 18 0D 00 12 02 8B",
        ),
    ];

    let bundle = ar_rfl2j();
    for (path, expected) in cases {
        let values = load_values(&manifest_path(path)).unwrap();
        let result = render_operation(&bundle, "set-clock-timer", &values).unwrap();
        let frame = result.frame.as_ref().unwrap();
        assert_eq!(format_hex(frame), expected, "{path}");
        assert_eq!(
            frame[7..]
                .iter()
                .fold(0_u8, |sum, byte| sum.wrapping_add(*byte)),
            0
        );
    }
}

#[test]
fn measured_special_commands_match_sixteen_byte_frames() {
    let cases = [
        (
            "internal-clean-start",
            "14 63 00 10 10 FE 09 C1 60 01 00 00 FE 9F 00 41",
        ),
        (
            "outdoor-quiet-low",
            "14 63 00 10 10 FE 09 C1 40 01 00 00 FE BF 00 41",
        ),
        (
            "outdoor-quiet-standard",
            "14 63 00 10 10 FE 09 C1 40 00 00 00 FF BF 00 41",
        ),
        (
            "query-notification-status",
            "14 63 00 10 10 FE 09 C1 14 01 00 00 FE EB 00 41",
        ),
        (
            "voice-volume-1",
            "14 63 00 10 10 FE 09 C1 11 01 00 00 FE EE 00 41",
        ),
        (
            "voice-volume-4",
            "14 63 00 10 10 FE 09 C1 11 04 00 00 FB EE 00 41",
        ),
        (
            "voice-volume-7",
            "14 63 00 10 10 FE 09 C1 11 07 00 00 F8 EE 00 41",
        ),
        (
            "install-position-left",
            "14 63 00 10 10 FE 09 C1 01 03 00 00 FC FE 00 41",
        ),
        (
            "install-position-center",
            "14 63 00 10 10 FE 09 C1 01 02 00 00 FD FE 00 41",
        ),
        (
            "install-position-right",
            "14 63 00 10 10 FE 09 C1 01 01 00 00 FE FE 00 41",
        ),
    ];

    let bundle = ar_rfl2j();
    for (operation, expected) in cases {
        let result = render_operation(&bundle, operation, &Default::default()).unwrap();
        assert_eq!(
            format_hex(result.frame.as_ref().unwrap()),
            expected,
            "{operation}"
        );
        assert_eq!(result.only_signal().unwrap().pulses.len(), 130);
    }
}

#[test]
fn inferred_intermediate_voice_volume_commands_follow_measured_formula() {
    let cases = [
        ("voice-volume-2", 0x02, 0xfd),
        ("voice-volume-3", 0x03, 0xfc),
        ("voice-volume-5", 0x05, 0xfa),
        ("voice-volume-6", 0x06, 0xf9),
    ];
    let bundle = ar_rfl2j();
    for (operation, level, complement) in cases {
        let result = render_operation(&bundle, operation, &Default::default()).unwrap();
        let frame = result.frame.as_ref().unwrap();
        assert_eq!(frame[9], level, "{operation}");
        assert_eq!(frame[12], complement, "{operation}");
        assert_eq!(frame.len(), 16);
    }
}
