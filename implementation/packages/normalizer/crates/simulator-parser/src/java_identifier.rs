//! Java source identifier classification. Source positions remain UTF-8 bytes.
//! The classification is applied after Java's source Unicode escape translation.
#[path = "java_identifier_ranges.rs"]
mod ranges;

const START: u8 = 1;
const PART: u8 = 2;
const IGNORABLE: u8 = 4;

fn flags(c: char) -> u8 {
    if c.is_ascii() {
        return match c as u8 {
            b'A'..=b'Z' | b'a'..=b'z' | b'_' | b'$' => START | PART,
            b'0'..=b'9' => PART,
            0..=8 | 14..=27 | 127 => PART | IGNORABLE,
            _ => 0,
        };
    }
    let value = c as u32;
    ranges::RANGES
        .binary_search_by(|&(start, end, _)| {
            if end < value {
                std::cmp::Ordering::Less
            } else if start > value {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .ok()
        .map_or(0, |index| ranges::RANGES[index].2)
}

pub(super) fn is_start(c: char) -> bool {
    flags(c) & START != 0
}

pub(super) fn is_part(c: char) -> bool {
    flags(c) & PART != 0
}

pub(super) fn is_ignorable(c: char) -> bool {
    flags(c) & IGNORABLE != 0
}

pub(super) fn scan(source: &str) -> Option<(&str, bool)> {
    let mut chars = source.char_indices();
    let (_, first) = chars.next()?;
    if !is_start(first) {
        return None;
    }
    let mut ignorable = false;
    for (index, c) in chars {
        let kind = flags(c);
        if kind & PART == 0 {
            return Some((&source[..index], ignorable));
        }
        ignorable |= kind & IGNORABLE != 0;
    }
    Some((source, ignorable))
}
