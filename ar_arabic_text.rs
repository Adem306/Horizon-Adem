//! Arabic support for the launcher's glyph-by-glyph text renderer.
//!
//! The renderer lays out one glyph per `char`, left to right, with no shaping.
//! Arabic therefore has to be prepared first: letters are swapped for their
//! joined presentation forms, and the line is reordered into the visual order
//! the renderer draws (a right-to-left paragraph with left-to-right runs for
//! Latin text and numbers). Text without Arabic is returned untouched.
use std::borrow::Cow;

/// `(base letter, final form, initial form, medial form)`; `0` means no such form.
/// A letter with an initial form joins on both sides, one with only a final form
/// joins to the letter before it, and one with neither (hamza) never joins.
const FORMS: &[(u32, u32, u32, u32)] = &[
    (0x0621, 0x0000, 0x0000, 0x0000),
    (0x0622, 0xFE82, 0x0000, 0x0000),
    (0x0623, 0xFE84, 0x0000, 0x0000),
    (0x0624, 0xFE86, 0x0000, 0x0000),
    (0x0625, 0xFE88, 0x0000, 0x0000),
    (0x0626, 0xFE8A, 0xFE8B, 0xFE8C),
    (0x0627, 0xFE8E, 0x0000, 0x0000),
    (0x0628, 0xFE90, 0xFE91, 0xFE92),
    (0x0629, 0xFE94, 0x0000, 0x0000),
    (0x062A, 0xFE96, 0xFE97, 0xFE98),
    (0x062B, 0xFE9A, 0xFE9B, 0xFE9C),
    (0x062C, 0xFE9E, 0xFE9F, 0xFEA0),
    (0x062D, 0xFEA2, 0xFEA3, 0xFEA4),
    (0x062E, 0xFEA6, 0xFEA7, 0xFEA8),
    (0x062F, 0xFEAA, 0x0000, 0x0000),
    (0x0630, 0xFEAC, 0x0000, 0x0000),
    (0x0631, 0xFEAE, 0x0000, 0x0000),
    (0x0632, 0xFEB0, 0x0000, 0x0000),
    (0x0633, 0xFEB2, 0xFEB3, 0xFEB4),
    (0x0634, 0xFEB6, 0xFEB7, 0xFEB8),
    (0x0635, 0xFEBA, 0xFEBB, 0xFEBC),
    (0x0636, 0xFEBE, 0xFEBF, 0xFEC0),
    (0x0637, 0xFEC2, 0xFEC3, 0xFEC4),
    (0x0638, 0xFEC6, 0xFEC7, 0xFEC8),
    (0x0639, 0xFECA, 0xFECB, 0xFECC),
    (0x063A, 0xFECE, 0xFECF, 0xFED0),
    (0x0641, 0xFED2, 0xFED3, 0xFED4),
    (0x0642, 0xFED6, 0xFED7, 0xFED8),
    (0x0643, 0xFEDA, 0xFEDB, 0xFEDC),
    (0x0644, 0xFEDE, 0xFEDF, 0xFEE0),
    (0x0645, 0xFEE2, 0xFEE3, 0xFEE4),
    (0x0646, 0xFEE6, 0xFEE7, 0xFEE8),
    (0x0647, 0xFEEA, 0xFEEB, 0xFEEC),
    (0x0648, 0xFEEE, 0x0000, 0x0000),
    (0x0649, 0xFEF0, 0x0000, 0x0000),
    (0x064A, 0xFEF2, 0xFEF3, 0xFEF4),
];

/// Lam followed by an alef variant: `(alef, isolated ligature, final ligature)`.
const LAM_ALEF: &[(u32, u32, u32)] = &[
    (0x0622, 0xFEF5, 0xFEF6),
    (0x0623, 0xFEF7, 0xFEF8),
    (0x0625, 0xFEF9, 0xFEFA),
    (0x0627, 0xFEFB, 0xFEFC),
];

fn ch(code: u32) -> char {
    char::from_u32(code).unwrap_or('\u{FFFD}')
}

fn lookup(c: char) -> Option<(u32, u32, u32, u32)> {
    let code = c as u32;
    FORMS.iter().copied().find(|f| f.0 == code)
}

/// Whether `text` contains Arabic-script letters that need preparing.
pub fn has_arabic(text: &str) -> bool {
    text.chars().any(|c| matches!(c, '\u{0600}'..='\u{06FF}'))
}

/// Short vowel marks and tatweel are dropped: the renderer cannot stack them.
fn is_dropped(c: char) -> bool {
    matches!(c, '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{0640}')
}

/// Replace Arabic letters with the form that matches their neighbours.
fn shape(text: &str) -> Vec<char> {
    let chars: Vec<char> = text.chars().filter(|c| !is_dropped(*c)).collect();
    let mut out = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let Some((_, fin, init, med)) = lookup(c) else {
            out.push(c);
            i += 1;
            continue;
        };
        let prev_joins = i > 0 && lookup(chars[i - 1]).is_some_and(|p| p.2 != 0);
        if c == '\u{0644}' {
            if let Some(next) = chars.get(i + 1) {
                if let Some(lig) = LAM_ALEF.iter().find(|l| l.0 == *next as u32) {
                    out.push(ch(if prev_joins { lig.2 } else { lig.1 }));
                    i += 2;
                    continue;
                }
            }
        }
        let next_joins = init != 0
            && chars
                .get(i + 1)
                .and_then(|n| lookup(*n))
                .is_some_and(|n| n.1 != 0);
        let form = if prev_joins && next_joins && med != 0 {
            med
        } else if prev_joins && fin != 0 {
            fin
        } else if next_joins {
            init
        } else {
            c as u32
        };
        out.push(ch(form));
        i += 1;
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dir {
    Rtl,
    Ltr,
    Neutral,
}

fn dir(c: char) -> Dir {
    match c {
        // Invisible direction marks: let translators pin the direction of a neighbour.
        '\u{200E}' => Dir::Ltr,
        '\u{200F}' => Dir::Rtl,
        '\u{0600}'..='\u{06FF}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}' => Dir::Rtl,
        c if c.is_alphanumeric() => Dir::Ltr,
        _ => Dir::Neutral,
    }
}

fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        '‹' => '›',
        '›' => '‹',
        other => other,
    }
}

/// A bracket pair takes the direction of what it encloses: Latin-only content that
/// follows Latin text keeps its brackets left-to-right, otherwise they follow the
/// right-to-left paragraph (so `(.hmod)` and `(Default)` both read correctly).
fn resolve_bracket_pairs(line: &[char], dirs: &mut [Dir]) {
    let strong: Vec<Dir> = dirs.to_vec();
    let mut stack: Vec<(char, usize)> = Vec::new();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (i, c) in line.iter().enumerate() {
        match c {
            '(' | '[' | '{' => stack.push((*c, i)),
            ')' | ']' | '}' => {
                let open = match c {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                if let Some(pos) = stack.iter().rposition(|(o, _)| *o == open) {
                    pairs.push((stack[pos].1, i));
                    stack.truncate(pos);
                }
            }
            _ => {}
        }
    }
    pairs.sort_unstable();
    for (open, close) in pairs {
        let inside = &strong[open + 1..close];
        let resolved = if inside.contains(&Dir::Rtl) {
            Some(Dir::Rtl)
        } else if inside.contains(&Dir::Ltr) {
            let before = strong[..open].iter().rev().copied().find(|d| *d != Dir::Neutral);
            Some(if before == Some(Dir::Ltr) { Dir::Ltr } else { Dir::Rtl })
        } else {
            None
        };
        if let Some(d) = resolved {
            dirs[open] = d;
            dirs[close] = d;
        }
    }
}

/// Reorder one shaped line from logical to left-to-right drawing order.
fn reorder(line: &[char]) -> Vec<char> {
    let mut dirs: Vec<Dir> = line.iter().map(|c| dir(*c)).collect();
    resolve_bracket_pairs(line, &mut dirs);
    // A neutral run between two left-to-right letters stays left-to-right;
    // every other neutral follows the right-to-left paragraph.
    let mut i = 0;
    while i < dirs.len() {
        if dirs[i] != Dir::Neutral {
            i += 1;
            continue;
        }
        let start = i;
        while i < dirs.len() && dirs[i] == Dir::Neutral {
            i += 1;
        }
        let before = start.checked_sub(1).map(|k| dirs[k]);
        let after = dirs.get(i).copied();
        let resolved = if before == Some(Dir::Ltr) && after == Some(Dir::Ltr) {
            Dir::Ltr
        } else {
            Dir::Rtl
        };
        for d in &mut dirs[start..i] {
            *d = resolved;
        }
    }
    let mut runs: Vec<(Dir, usize, usize)> = Vec::new();
    for (index, d) in dirs.iter().enumerate() {
        match runs.last_mut() {
            Some(run) if run.0 == *d => run.2 = index + 1,
            _ => runs.push((*d, index, index + 1)),
        }
    }
    let mut out = Vec::with_capacity(line.len());
    for (d, start, end) in runs.into_iter().rev() {
        if d == Dir::Rtl {
            out.extend(line[start..end].iter().rev().map(|c| mirror(*c)));
        } else {
            out.extend_from_slice(&line[start..end]);
        }
    }
    out.retain(|c| !matches!(c, '\u{200E}' | '\u{200F}'));
    out
}

/// The text exactly as the left-to-right renderer must draw it.
pub fn to_visual(text: &str) -> Cow<'_, str> {
    if !has_arabic(text) {
        return Cow::Borrowed(text);
    }
    let lines: Vec<String> = text
        .split('\n')
        .map(|line| reorder(&shape(line)).into_iter().collect())
        .collect();
    Cow::Owned(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_is_untouched() {
        assert!(matches!(to_visual("Play Minecraft 26.3"), Cow::Borrowed(_)));
    }

    #[test]
    fn letters_take_their_joined_forms() {
        // alef (never joins forward) + lam + ain + beh
        let shaped: String = shape("العب").into_iter().collect();
        assert_eq!(shaped, "\u{0627}\u{FEDF}\u{FECC}\u{FE90}");
    }

    #[test]
    fn lam_alef_becomes_one_ligature() {
        assert_eq!(shape("لا"), vec!['\u{FEFB}']);
        assert_eq!(shape("بلا"), vec!['\u{FE91}', '\u{FEFC}']);
    }

    #[test]
    fn isolated_letters_keep_their_base_code() {
        assert_eq!(shape("ب"), vec!['\u{0628}']);
        assert_eq!(shape("ء"), vec!['\u{0621}']);
    }

    #[test]
    fn latin_and_numbers_keep_order_inside_rtl_text() {
        let visual = to_visual("العب Minecraft 26.3").into_owned();
        assert!(visual.starts_with("Minecraft 26.3 "), "{visual}");
        let bullet = to_visual("A • ب").into_owned();
        assert_eq!(bullet, "\u{0628} • A");
    }

    #[test]
    fn punctuation_between_latin_runs_stays_left_to_right() {
        let visual = to_visual("Vulkan / OpenGL ES ب").into_owned();
        assert!(visual.ends_with("Vulkan / OpenGL ES"), "{visual}");
    }

    #[test]
    fn brackets_are_mirrored_in_reversed_runs() {
        let visual = to_visual("(ب)").into_owned();
        assert_eq!(visual, "(\u{0628})");
    }

    #[test]
    fn latin_brackets_after_latin_stay_put() {
        let visual = to_visual("التحكم: MCPE (Default) (Default)").into_owned();
        assert!(visual.starts_with("MCPE (Default) (Default)"), "{visual}");
    }

    #[test]
    fn direction_mark_keeps_a_leading_dot_in_place() {
        let visual = to_visual("مفعّل (\u{200E}.hmod)").into_owned();
        assert!(visual.starts_with("(.hmod)"), "{visual}");
    }

    #[test]
    fn chevrons_are_mirrored_at_the_end_of_a_label() {
        let visual = to_visual("إيقاف ›").into_owned();
        assert!(visual.starts_with("\u{2039} "), "{visual}");
    }

    #[test]
    fn marks_are_dropped_and_newlines_kept() {
        let visual = to_visual("بَ\nب").into_owned();
        assert_eq!(visual, "\u{0628}\n\u{0628}");
    }
}
