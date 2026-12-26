use super::*;

fn emulator(rows: u16, columns: u16, scrollback: usize) -> TerminalEmulator {
    TerminalEmulator::new(PtyDimensions { columns, rows }, scrollback).unwrap()
}

mod dec_special_graphics_are_chunk_stable;

mod terminal_emulation_tracks_cursor_styles_unicode_and_modes;

mod ux_terminal_adapter_snapshot_is_complete_bounded_and_parser_owned;

mod terminal_emulation_bounds_and_restores_scrollback_snapshots;

#[test]
fn native_scan_counts_lines_and_respects_split_escape_and_shift_sequences() {
    use std::borrow::Cow;
    let mut charset = TerminalCharsetNormalizer::default();
    for n in [
        0,
        1,
        15,
        16,
        17,
        31,
        32,
        33,
        4095,
        4096,
        MAX_TERMINAL_FEED_BYTES,
    ] {
        let plain = vec![b'\n'; n];
        let (bytes, lines) = charset.normalize(&plain);
        assert!(matches!(bytes, Cow::Borrowed(_)));
        assert_eq!(lines, n as u64);
    }
    let all: Vec<u8> = (0..=255).collect();
    for &value in &all {
        let mut decoder = TerminalCharsetNormalizer::default();
        let (bytes, count) = decoder.normalize(std::slice::from_ref(&value));
        assert_eq!(count, u64::from(value == b'\n'));
        assert_eq!(
            matches!(bytes, Cow::Owned(_)),
            matches!(value, 0x0e | 0x0f | 0x1b)
        );
    }
    charset.normalize(b"\x1b)");
    charset.normalize(b"0");
    charset.normalize(b"\x0e");
    assert_eq!(charset.normalize(b"lqk").0.as_ref(), "┌─┐".as_bytes());
    charset.normalize(b"\x0f");
    assert!(matches!(charset.normalize(b"lqk").0, Cow::Borrowed(_)));
}
