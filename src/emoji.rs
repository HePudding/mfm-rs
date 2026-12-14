//! UTF-8 prefix recognizer for the Unicode emoji grammar of mfm-js 0.28.0.

include!("emoji/table.rs");

#[inline]
pub(crate) const fn possible_start(byte: u8) -> bool {
    HEAD[byte as usize] != 0
}

#[inline]
pub(crate) fn possible_pair(first: u8, second: u8) -> bool {
    let mask = MASKS[usize::from(HEAD[usize::from(first)])];
    (mask >> (second & 63)) & 1 != 0
}

/// The Unicode alphabet is partitioned into blocks of 64 shared pages.
/// Code points equivalent in every state map to the same 7-bit symbol.
#[inline]
fn symbol(c: char) -> u8 {
    let cp = c as usize;
    let Some(&block) = BLOCKS.get(cp >> 12) else {
        return 0;
    };
    let page = PAGES[usize::from(block) * 64 + ((cp >> 6) & 63)];
    SYMBOLS[usize::from(page) * 64 + (cp & 63)]
}

/// Return the matched byte length, or zero for plain text.
///
/// A transition packs a row number and an accepting bit. Remember the last
/// complete emoji while trying a longer sequence (e.g. a ZWJ family). The
/// table is acyclic, so a failed prefix takes at most ten scalar steps.
#[inline]
pub(crate) fn match_len(input: &str) -> usize {
    let [first, second, ..] = *input.as_bytes() else {
        return 0;
    };
    // Reject common misses (ASCII digits and Japanese kana) before decoding.
    if !possible_pair(first, second) {
        return 0;
    }
    let mut state = START;
    let mut matched = 0;
    for (i, c) in input.char_indices() {
        let sym = symbol(c);
        if sym == 0 {
            break;
        }
        let base = OFFSETS[usize::from(state >> 1)];
        let edge = EDGES[usize::from(base) + usize::from(sym)];
        // Sparse rows overlap. Ignore slots belonging to a different row.
        if edge & 127 != u16::from(sym) {
            break;
        }
        state = edge >> 7;
        match state {
            1 => return i + c.len_utf8(),
            2 => return 0, // VS15 forces text presentation on selected bases.
            _ if state & 1 != 0 => matched = i + c.len_utf8(),
            _ => {}
        }
    }
    matched
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composite_sequences_and_prefix_fallback() {
        for emoji in ["0\u{20e3}", "#️⃣", "*️⃣", "🏳️‍🌈", "👨🏿‍❤️‍💋‍👨🏻", "👩‍🚒", "🇯🇵", "🫪"]
        {
            assert!(possible_start(emoji.as_bytes()[0]));
            assert_eq!(match_len(emoji), emoji.len());
            assert_eq!(match_len(&format!("{emoji}🎉")), emoji.len());
        }
        assert_eq!(match_len("👨🏿‍❤️‍💋‍"), "👨🏿".len());
        assert_eq!(match_len("🇦🇦"), "🇦".len());
        assert_eq!(match_len("👁‍🗨️"), "👁‍🗨".len());
        assert_eq!(match_len("👁️‍🗨️"), "👁️".len());
    }

    #[test]
    fn presentation_selectors_follow_the_base() {
        for text in [
            "",
            "x😀",
            "\r",
            "\n",
            "#",
            "9️",
            "©",
            "\u{fe0f}",
            "❤\u{fe0e}",
        ] {
            assert_eq!(match_len(text), 0);
        }
        assert_eq!(match_len("©️"), "©️".len());
        assert_eq!(match_len("❤️️"), "❤️".len());
        assert_eq!(match_len("😀\u{fe0e}"), "😀".len());
        assert_eq!(match_len("♾\u{fe0e}"), "♾".len());
        assert_eq!(match_len("♾\u{fe0f}"), "♾".len());
    }
}
