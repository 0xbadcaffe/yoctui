use super::*;

mod ansi_controls_do_not_swallow_text_after_punctuation_finals;

mod truncation_covers_every_multibyte_boundary;

#[test]
fn byte_search_respects_slice_boundaries_and_nuls() {
    for needle in 0..=255 {
        let mut bytes = [!needle; 259];
        bytes[0] = needle;
        bytes[258] = needle;
        for end in 1..=bytes.len() {
            let slice = &bytes[1..end];
            assert_eq!(
                find_byte(slice, needle),
                slice.iter().position(|b| *b == needle)
            );
        }
    }
}
