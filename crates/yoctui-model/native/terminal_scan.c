// SPDX-License-Identifier: MIT
#include <stddef.h>
#include <stdint.h>

// Process at most one bounded PTY feed. Each result fits in a uint32_t
// because the caller caps the input at 64 KiB. No reads past the last byte.
struct terminal_scan {
    uint32_t line_feeds;
    uint32_t charset_controls;
};

struct terminal_scan yoctui_scan_terminal(const unsigned char *input, size_t length) {
    uint32_t lines = 0;
    uint32_t controls = 0;
    for (size_t i = 0; i < length; ++i) {
        unsigned char byte = input[i];
        lines += byte == '\n';
        // SO, SI and ESC are the only bytes that leave the plain G0/G1 path.
        controls |= (byte == 0x0e) | (byte == 0x0f) | (byte == 0x1b);
    }
    struct terminal_scan result = { lines, controls };
    return result;
}
