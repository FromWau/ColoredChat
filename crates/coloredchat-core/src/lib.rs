//! Send-side chat color expansion for TF2/Northstar. Two token families, all
//! FOREGROUND colors (background `4x`/`48;…` and attribute `1-9` SGR codes are NOT
//! supported — they don't render AND crash the chat renderer, so we never emit them):
//!
//!  * Server-Utilities semantic tokens (feature parity with `FSU_FormatString`,
//!    default theme): `%F` header  `%H` highlight  `%T` text  `%A` admin
//!    `%O` owner  `%E` error  `%S` success  `%N` announce  `%0` reset
//!  * Simple named colors: `%red %green %yellow %blue %magenta %cyan %white %black`
//!    and bright `%bred %bgreen %byellow %bblue %bmagenta %bcyan %bwhite %bblack`,
//!    plus `%reset`.
//!  * `#rrggbb` 24-bit hex color (each channel capped at 245 — 255 renders white).
//!
//! 8-bit palette (`\x1b[38;5;Xm`) and 24-bit RGB both verified to render.

const ESC: char = '\u{1b}';

/// FSU caps each RGB channel at 245 (a value of 255 renders as white).
const CHANNEL_CAP: u8 = 245;

/// FSU `%X` single-letter token -> ANSI (default-theme colors).
fn token_ansi(letter: u8) -> Option<&'static str> {
    Some(match letter {
        b'F' => "\u{1b}[38;5;214m",         // header   (palette 214, orange)
        b'H' => "\u{1b}[38;2;41;163;240m",  // highlight #29a3f0
        b'T' => "\u{1b}[38;2;163;219;245m", // text      #a3dbff (255->245)
        b'A' => "\u{1b}[94m",               // admin     (bright blue)
        b'O' => "\u{1b}[92m",               // owner     (bright green)
        b'E' => "\u{1b}[38;5;203m",         // error     (palette 203, red)
        b'S' => "\u{1b}[38;5;192m",         // success   (palette 192, green)
        b'N' => "\u{1b}[38;2;240;185;48m",  // announce  #f0b930
        b'0' => "\u{1b}[0m",                // reset
        _ => return None,
    })
}

/// `%name` simple named colors. Listed longest-first so e.g. `bred` is tried
/// before any shorter overlap. Returns (ansi, byte-length-of-name) on a prefix
/// match. None collide with the FSU single letters (no name starts with F/H/T/A/O/E/S/N/0).
fn named_ansi(rest: &str) -> Option<(&'static str, usize)> {
    const NAMED: &[(&str, &str)] = &[
        ("bmagenta", "\u{1b}[95m"),
        ("byellow", "\u{1b}[93m"),
        ("bblack", "\u{1b}[90m"),
        ("bgreen", "\u{1b}[92m"),
        ("bwhite", "\u{1b}[97m"),
        ("magenta", "\u{1b}[35m"),
        ("bblue", "\u{1b}[94m"),
        ("bcyan", "\u{1b}[96m"),
        ("yellow", "\u{1b}[33m"),
        ("reset", "\u{1b}[0m"),
        ("green", "\u{1b}[32m"),
        ("black", "\u{1b}[30m"),
        ("white", "\u{1b}[37m"),
        ("bred", "\u{1b}[91m"),
        ("blue", "\u{1b}[34m"),
        ("cyan", "\u{1b}[36m"),
        ("red", "\u{1b}[31m"),
    ];
    for (name, code) in NAMED {
        if rest.starts_with(name) {
            return Some((code, name.len()));
        }
    }
    None
}

/// Expand FSU `%X` tokens, `%name` colors, and `#rrggbb` hex into ANSI escape
/// codes. Returns `Some(expanded)` only if something was replaced; a stray `%`/`#`
/// and UTF-8 content are left verbatim. No trailing reset (chat resets per line).
pub fn expand_tags(input: &str) -> Option<String> {
    if !input.contains('%') && !input.contains('#') {
        return None;
    }
    let b = input.as_bytes();
    let mut out = String::with_capacity(input.len() + 16);
    let mut changed = false;
    let mut i = 0;

    while i < b.len() {
        if b[i] == b'%' && i + 1 < b.len() {
            // 1) FSU single-letter token
            if let Some(code) = token_ansi(b[i + 1]) {
                out.push_str(code);
                changed = true;
                i += 2;
                continue;
            }
            // 2) named color
            if let Some((code, len)) = named_ansi(&input[i + 1..]) {
                out.push_str(code);
                changed = true;
                i += 1 + len;
                continue;
            }
        }
        // 3) #rrggbb hex color
        if b[i] == b'#' && i + 7 <= b.len() {
            let hex = &input[i + 1..i + 7];
            if hex.bytes().all(|x| x.is_ascii_hexdigit()) {
                let r = u8::from_str_radix(&hex[0..2], 16).unwrap().min(CHANNEL_CAP);
                let g = u8::from_str_radix(&hex[2..4], 16).unwrap().min(CHANNEL_CAP);
                let bl = u8::from_str_radix(&hex[4..6], 16).unwrap().min(CHANNEL_CAP);
                out.push(ESC);
                out.push_str(&format!("[38;2;{};{};{}m", r, g, bl));
                changed = true;
                i += 7;
                continue;
            }
        }
        // copy one UTF-8 char verbatim (ASCII markers never collide with multibyte)
        let len = utf8_len(b[i]);
        out.push_str(&input[i..i + len]);
        i += len;
    }

    if changed {
        Some(out)
    } else {
        None
    }
}

/// Byte length of the UTF-8 char starting with `first` (always a leading byte).
fn utf8_len(first: u8) -> usize {
    match first {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fsu_highlight_and_reset() {
        assert_eq!(
            expand_tags("%Hhi%0").as_deref(),
            Some("\u{1b}[38;2;41;163;240mhi\u{1b}[0m")
        );
    }

    #[test]
    fn named_basic_colors() {
        assert_eq!(expand_tags("%redhi").as_deref(), Some("\u{1b}[31mhi"));
        assert_eq!(
            expand_tags("%bluetext%reset").as_deref(),
            Some("\u{1b}[34mtext\u{1b}[0m")
        );
    }

    #[test]
    fn named_bright_variants() {
        assert_eq!(expand_tags("%bredX").as_deref(), Some("\u{1b}[91mX"));
        assert_eq!(expand_tags("%bblackX").as_deref(), Some("\u{1b}[90mX"));
    }

    #[test]
    fn fsu_and_named_mixed() {
        // %H (FSU highlight) then %red (named) in one message
        assert_eq!(
            expand_tags("%Hx%redy").as_deref(),
            Some("\u{1b}[38;2;41;163;240mx\u{1b}[31my")
        );
    }

    #[test]
    fn hex_color_caps_at_245() {
        assert_eq!(
            expand_tags("#ff8000orange").as_deref(),
            Some("\u{1b}[38;2;245;128;0morange")
        );
    }

    #[test]
    fn no_tokens_returns_none() {
        assert_eq!(expand_tags("plain message"), None);
        assert_eq!(expand_tags("50% off"), None);
        assert_eq!(expand_tags("%zznope"), None); // unknown token + name
        assert_eq!(expand_tags("ranked #3 player"), None);
    }

    #[test]
    fn preserves_utf8() {
        assert_eq!(
            expand_tags("héllo %greenok").as_deref(),
            Some("héllo \u{1b}[32mok")
        );
    }
}
