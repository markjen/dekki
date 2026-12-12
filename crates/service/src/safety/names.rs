//! Server-side validation for user-provided names (#71).
//!
//! Display names and table titles are user-generated content (App Store
//! guideline 1.2 / Play policy). Every name the service stores goes
//! through [`validate_name`], which enforces, in order:
//!
//! 1. non-empty after trimming, and within the kind's length limit
//!    (counted in characters, not bytes);
//! 2. no control, format, line/paragraph-separator or zero-width
//!    characters;
//! 3. NFC normalization (the canonicalized form is what is stored);
//! 4. no confusable spoofing: fullwidth Latin is rejected outright, and a
//!    name may not mix ASCII letters with lookalike letters from another
//!    script (Cyrillic `а` for `a`, Greek `ο` for `o`, ...). A name written
//!    wholly in one non-Latin script is fine;
//! 5. no blocked or reserved word, matched against a skeleton that folds
//!    confusables and leetspeak (`0` → `o`, `@` → `a`, ...) and NFKD-folds
//!    accented and compatibility characters to their base letters, so
//!    separator, leet, accent and stylized-letter evasion does not slip
//!    past. Digits with no leet letter (`2`, `6`, `9`) are separators in
//!    the skeleton, so digit insertion (`f2uck`, `adm2in`) and digit
//!    suffixes (`admin2`) do not slip past either. Latin letters with
//!    no NFKD decomposition fold to their conventional transliteration
//!    (`ß` → `ss`, `ø` → `o`, `đ` → `d`, ...), so substituting one
//!    (`aßhole`, `pørn`, `đick`) does not slip past either.
//!
//! The rejection carries a stable machine-readable code
//! ([`NameRejection::code`]) so clients can show a specific message and
//! the wire can carry it in `ErrorInfo` metadata (`name_reason`).
//! The client-side mirror lives in
//! `app/lib/features/lobby/report_name_validation.dart` and must stay in
//! sync with the tables and limits here; the server is authoritative.

use unicode_normalization::UnicodeNormalization;

use crate::safety::blocklist::{BLOCKED_WORDS, COMPACTED_EXCEPTIONS, RESERVED_WORDS};

/// Longest display name, in characters.
pub const MAX_DISPLAY_NAME_CHARS: usize = 32;
/// Longest table title, in characters.
pub const MAX_TABLE_TITLE_CHARS: usize = 64;

/// Which kind of name is being validated; the limits differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameKind {
    /// A member's display name.
    DisplayName,
    /// A table title.
    TableTitle,
}

impl NameKind {
    /// The length limit for this kind, in characters.
    #[must_use]
    pub const fn max_chars(self) -> usize {
        match self {
            Self::DisplayName => MAX_DISPLAY_NAME_CHARS,
            Self::TableTitle => MAX_TABLE_TITLE_CHARS,
        }
    }

    /// The `name_kind` value carried in `ErrorInfo` metadata.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::DisplayName => "display_name",
            Self::TableTitle => "table_title",
        }
    }
}

/// Why a name was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameRejection {
    /// Empty, or only whitespace.
    Empty,
    /// Longer than the kind's limit.
    TooLong {
        /// The limit that was exceeded, in characters.
        max: usize,
    },
    /// Contains a control, format, separator or zero-width character.
    InvalidCharacter,
    /// Fullwidth Latin, or ASCII letters mixed with lookalike letters
    /// from another script.
    Confusable,
    /// Matches an entry in the blocklist.
    BlockedWord,
    /// Impersonates the product or a staff role.
    ReservedWord,
}

impl NameRejection {
    /// The stable `name_reason` code for the wire and for clients.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong { .. } => "too_long",
            Self::InvalidCharacter => "invalid_character",
            Self::Confusable => "confusable",
            Self::BlockedWord => "blocked_word",
            Self::ReservedWord => "reserved_word",
        }
    }
}

/// Lookalike letters that a spoof name borrows from another script, each
/// mapped to the ASCII letter it imitates. Only the classic homoglyphs are
/// listed: a name that mixes these with ASCII letters is a spoof attempt,
/// while a name written wholly in Cyrillic or Greek is untouched.
const CONFUSABLES: &[(char, char)] = &[
    // Cyrillic.
    ('а', 'a'),
    ('е', 'e'),
    ('о', 'o'),
    ('р', 'p'),
    ('с', 'c'),
    ('х', 'x'),
    ('у', 'y'),
    ('і', 'i'),
    ('ј', 'j'),
    ('ѕ', 's'),
    ('һ', 'h'),
    ('ԁ', 'd'),
    ('к', 'k'),
    ('м', 'm'),
    ('н', 'h'),
    ('т', 't'),
    ('в', 'b'),
    // Greek.
    ('α', 'a'),
    ('ε', 'e'),
    ('ι', 'i'),
    ('κ', 'k'),
    ('ν', 'v'),
    ('ο', 'o'),
    ('ρ', 'p'),
    ('τ', 't'),
    ('χ', 'x'),
    ('υ', 'u'),
    ('η', 'n'),
    ('μ', 'u'),
    ('ω', 'w'),
    ('ϲ', 'c'),
];

/// Leetspeak substitutions folded only for blocklist matching.
const LEET: &[(char, char)] = &[
    ('0', 'o'),
    ('1', 'i'),
    ('3', 'e'),
    ('4', 'a'),
    ('5', 's'),
    ('7', 't'),
    ('8', 'b'),
    ('@', 'a'),
    ('$', 's'),
    ('!', 'i'),
    ('v', 'u'),
];

/// Latin letters with no NFKD decomposition, folded to their
/// conventional ASCII transliteration for blocklist matching. Without
/// this they would be separators in the skeleton, so substituting one
/// for the letter(s) it stands for (`aßhole`, `pørn`, `đick`,
/// `admın`) would break the list match. Lowercase forms only; the
/// skeleton lowercases before folding. Keep in sync with the client
/// mirror in `report_name_validation.dart`.
const LATIN_FOLDS: &[(char, &str)] = &[
    ('ß', "ss"),
    ('æ', "ae"),
    ('œ', "oe"),
    ('þ', "th"),
    ('ø', "o"),
    ('đ', "d"),
    ('ð', "d"),
    ('ł', "l"),
    ('ħ', "h"),
    ('ŧ', "t"),
    ('ı', "i"),
    ('ŋ', "n"),
    ('ƒ', "f"),
    ('ĸ', "k"),
];

/// Validate `raw` as a name of `kind`.
///
/// Returns the stored form: trimmed and NFC-normalized. The caller stores
/// the returned string, never the raw input.
pub fn validate_name(kind: NameKind, raw: &str) -> Result<String, NameRejection> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(NameRejection::Empty);
    }
    if trimmed.chars().count() > kind.max_chars() {
        return Err(NameRejection::TooLong {
            max: kind.max_chars(),
        });
    }
    if trimmed.chars().any(is_disallowed_char) {
        return Err(NameRejection::InvalidCharacter);
    }
    let normalized: String = trimmed.nfc().collect();
    if has_confusable(&normalized) {
        return Err(NameRejection::Confusable);
    }
    let skeleton = skeleton(&normalized);
    // Repeated-letter evasion (`fuuuck`, `admiiin`) breaks the plain
    // skeleton match, so the lists are also matched against unstretched
    // variants of the skeleton (see `collapse_variants`). The plain
    // skeleton is checked too, so entries that are themselves a run
    // (`xxx`, `kkk`) keep matching. Keep in sync with the client mirror
    // in `report_name_validation.dart`.
    let variants = collapse_variants(&skeleton);
    if contains_blocked_word(&skeleton)
        || variants
            .iter()
            .any(|variant| contains_blocked_word(variant))
    {
        return Err(NameRejection::BlockedWord);
    }
    if contains_reserved_word(&skeleton)
        || variants
            .iter()
            .any(|variant| contains_reserved_word(variant))
    {
        return Err(NameRejection::ReservedWord);
    }
    Ok(normalized)
}

/// Control, format, line/paragraph-separator and zero-width characters.
/// `char::is_control` covers Cc; the ranges below cover every Cf
/// codepoint (including bidi controls/isolates, tag characters and the
/// byte-order mark) plus Zl/Zp. None of these has a visible glyph in a
/// name, so each is only usable to spoof or hide text. Keep in sync with
/// the client mirror in `report_name_validation.dart`.
fn is_disallowed_char(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{00ad}' // soft hyphen
            | '\u{0600}'..='\u{0605}' // Arabic number signs/marks
            | '\u{061c}' // Arabic letter mark (bidi mark)
            | '\u{06dd}' // Arabic end of ayah
            | '\u{070f}' // Syriac abbreviation mark
            | '\u{0890}'..='\u{0891}' // Arabic pound/piastre marks above
            | '\u{08e2}' // Arabic disputed end of ayah
            | '\u{180e}' // Mongolian vowel separator
            | '\u{200b}'..='\u{200f}' // zero-width space/joiners, LRM/RLM
            | '\u{2028}'..='\u{202e}' // line/paragraph separators, bidi controls
            | '\u{2060}'..='\u{2064}' // word joiner, invisible operators
            | '\u{2066}'..='\u{206f}' // bidi isolates, deprecated format chars
            | '\u{feff}' // byte-order mark
            | '\u{fff9}'..='\u{fffb}' // interlinear annotation anchors
            | '\u{110bd}' // Kaithi number sign
            | '\u{110cd}' // Kaithi number sign above
            | '\u{13430}'..='\u{1343f}' // Egyptian hieroglyph format controls
            | '\u{1bca0}'..='\u{1bca3}' // shorthand format controls
            | '\u{1d173}'..='\u{1d17a}' // musical symbol format controls
            | '\u{e0001}' // language tag
            | '\u{e0020}'..='\u{e007f}' // tag characters
        )
}

/// Whether the name spoofs ASCII: fullwidth Latin anywhere, or ASCII
/// letters mixed with lookalike letters from another script.
fn has_confusable(name: &str) -> bool {
    let mut has_ascii_letter = false;
    let mut has_lookalike = false;
    for c in name.chars() {
        if ('\u{ff01}'..='\u{ff5e}').contains(&c) {
            return true;
        }
        if c.is_ascii_alphabetic() {
            has_ascii_letter = true;
        } else if CONFUSABLES
            .iter()
            .any(|(from, _)| *from == c.to_lowercase().next().unwrap_or(c))
        {
            has_lookalike = true;
        }
    }
    has_ascii_letter && has_lookalike
}

/// The matching skeleton: NFKD-folded, lowercase, confusables, leet and
/// non-decomposing Latin letters folded to ASCII letters, every other character a separator —
/// including the digits with no leet letter (`2`, `6`, `9`), so a digit
/// inserted into or appended to a listed word (`f2uck`, `admin2`) is
/// separator evasion, which the list matching already catches, rather
/// than a token-breaking character. The NFKD fold
/// (with combining marks dropped) maps accented letters and
/// compatibility characters — mathematical bold, circled letters,
/// ligatures — to their base letters, so an accented or stylized
/// spelling of a blocked or reserved word matches the same lists as
/// the plain spelling. Innocent accented or stylized names are
/// unaffected: the fold is for matching only, never stored. Used for
/// blocklist and reserved-word matching only.
///
/// The Dart mirror has no normalization API, so it folds through the
/// generated table in `report_name_fold_table.dart`, which reproduces
/// this skeleton for every codepoint; the server stays authoritative.
fn skeleton(name: &str) -> String {
    let mut skeleton = String::new();
    for c in name
        .nfkd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
    {
        let lower = c.to_lowercase().next().unwrap_or(c);
        // Folds run before the ASCII passthrough: leet entries such as
        // `v` → `u` and `0` → `o` are ASCII themselves.
        if let Some((_, to)) = CONFUSABLES.iter().find(|(from, _)| *from == lower) {
            skeleton.push(*to);
        } else if let Some((_, to)) = LEET.iter().find(|(from, _)| *from == lower) {
            skeleton.push(*to);
        } else if let Some((_, to)) = LATIN_FOLDS.iter().find(|(from, _)| *from == lower) {
            skeleton.push_str(to);
        } else if lower.is_ascii_alphabetic() {
            skeleton.push(lower);
        } else {
            skeleton.push(' ');
        }
    }
    skeleton
}

/// Unstretched variants of the skeleton: every run of 3+ identical
/// characters may have stretched a single letter (`fuuuck` -> `fuck`)
/// or a double letter (`niggger`, `stafff`), so each such run collapses
/// to one or to two and every combination is a variant. Runs of two are
/// left alone: double letters are ordinary spelling (`bookkeeper`), and
/// collapsing them would create false matches (squeezed `nigger` is
/// `niger`, which passes). Matching only, never stored.
///
/// With more than six stretched runs the combinations would multiply
/// past 64, so only the two uniform variants (every run to one, every
/// run to two) are returned; that still catches a name stretched the
/// same way throughout. Returns no variants when nothing is stretched.
fn collapse_variants(skeleton: &str) -> Vec<String> {
    let chars: Vec<char> = skeleton.chars().collect();
    let mut runs: Vec<(char, usize)> = Vec::new();
    for c in chars {
        match runs.last_mut() {
            Some((last, count)) if *last == c => *count += 1,
            _ => runs.push((c, 1)),
        }
    }
    let stretched = runs.iter().filter(|(_, count)| *count >= 3).count();
    if stretched == 0 {
        return Vec::new();
    }
    if stretched > 6 {
        return [1, 2]
            .iter()
            .map(|keep| {
                runs.iter()
                    .flat_map(|(c, count)| {
                        std::iter::repeat_n(*c, if *count >= 3 { *keep } else { *count })
                    })
                    .collect()
            })
            .collect();
    }
    let mut variants = vec![String::new()];
    for (c, count) in runs {
        let keeps: &[usize] = if count >= 3 { &[1, 2] } else { &[count] };
        variants = variants
            .iter()
            .flat_map(|prefix| {
                keeps.iter().map(move |keep| {
                    let mut variant = prefix.clone();
                    variant.extend(std::iter::repeat_n(c, *keep));
                    variant
                })
            })
            .collect();
    }
    variants
}

/// Tokens of the skeleton: maximal runs of ASCII letters and digits.
fn tokens(skeleton: &str) -> impl Iterator<Item = &str> {
    skeleton
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
}

/// Whether any token is a blocked word, or a blocked word appears in the
/// compacted skeleton (separator evasion / concatenation), unless the
/// match sits inside a known innocent word.
fn contains_blocked_word(skeleton: &str) -> bool {
    if tokens(skeleton).any(|token| BLOCKED_WORDS.contains(&token)) {
        return true;
    }
    let compacted: String = skeleton
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    // An exception exempts only the occurrences that sit inside it:
    // `scunthorpe` covers its own embedded term, but must not also
    // exempt a second occurrence elsewhere (`Scunthorpe c.u.n.t`).
    // The compacted skeleton is ASCII, so byte offsets are exact.
    let exception_spans: Vec<(usize, usize)> = COMPACTED_EXCEPTIONS
        .iter()
        .flat_map(|exception| {
            occurrence_starts(&compacted, exception)
                .map(move |start| (start, start + exception.len()))
        })
        .collect();
    BLOCKED_WORDS.iter().any(|word| {
        occurrence_starts(&compacted, word).any(|start| {
            !exception_spans.iter().any(|(span_start, span_end)| {
                *span_start <= start && start + word.len() <= *span_end
            })
        })
    })
}

/// Every start offset of `needle` in `haystack`, including overlapping
/// occurrences (`match_indices` would skip those).
fn occurrence_starts<'a>(haystack: &'a str, needle: &'a str) -> impl Iterator<Item = usize> + 'a {
    (0..=haystack.len().saturating_sub(needle.len()))
        .filter(move |start| haystack[*start..].starts_with(needle))
}

/// Whether any token is a reserved word, or consecutive tokens join
/// to spell one (separator evasion: `a.d.m.i.n`, `ad-min`). Joining
/// stops at token boundaries, so innocent words that merely contain a
/// reserved word inside one token (`badminton`, `flagstaff`) pass —
/// unlike blocked words, reserved words get no compacted-substring
/// match. Keep in sync with the client mirror in
/// `report_name_validation.dart`.
fn contains_reserved_word(skeleton: &str) -> bool {
    let tokens: Vec<&str> = tokens(skeleton).collect();
    let longest = RESERVED_WORDS
        .iter()
        .map(|word| word.len())
        .max()
        .unwrap_or(0);
    tokens.iter().enumerate().any(|(start, _)| {
        let mut joined = String::new();
        tokens[start..].iter().any(|token| {
            joined.push_str(token);
            joined.len() <= longest && RESERVED_WORDS.contains(&joined.as_str())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_names_pass_and_trim() {
        assert_eq!(
            validate_name(NameKind::DisplayName, "  Sam  ").expect("trims"),
            "Sam"
        );
        assert_eq!(
            validate_name(NameKind::TableTitle, "Friday night Hold'em")
                .expect("apostrophe is fine"),
            "Friday night Hold'em"
        );
        // A name wholly in Cyrillic is not a spoof.
        assert_eq!(
            validate_name(NameKind::DisplayName, "Алексей").expect("one script"),
            "Алексей"
        );
        // Emoji and CJK are fine.
        assert_eq!(
            validate_name(NameKind::DisplayName, "龍🐉").expect("cjk and emoji"),
            "龍🐉"
        );
    }

    #[test]
    fn empty_and_too_long_are_rejected() {
        assert_eq!(
            validate_name(NameKind::DisplayName, "   "),
            Err(NameRejection::Empty)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, ""),
            Err(NameRejection::Empty)
        );
        let long = "a".repeat(MAX_DISPLAY_NAME_CHARS + 1);
        assert_eq!(
            validate_name(NameKind::DisplayName, &long),
            Err(NameRejection::TooLong {
                max: MAX_DISPLAY_NAME_CHARS
            })
        );
        let title = "a".repeat(MAX_TABLE_TITLE_CHARS);
        assert_eq!(
            validate_name(NameKind::TableTitle, &title).expect("title limit"),
            title
        );
        // Length is counted in characters, not bytes.
        let multibyte = "é".repeat(MAX_DISPLAY_NAME_CHARS + 1);
        assert_eq!(
            validate_name(NameKind::DisplayName, &multibyte),
            Err(NameRejection::TooLong {
                max: MAX_DISPLAY_NAME_CHARS
            })
        );
    }

    #[test]
    fn invisible_characters_are_rejected() {
        assert_eq!(
            validate_name(NameKind::DisplayName, "Sam\u{200b}"),
            Err(NameRejection::InvalidCharacter)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "Sa\u{202e}m"),
            Err(NameRejection::InvalidCharacter)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "Sam\u{feff}"),
            Err(NameRejection::InvalidCharacter)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "Sa\tm"),
            Err(NameRejection::InvalidCharacter)
        );
    }

    #[test]
    fn format_characters_are_rejected() {
        // Every Cf codepoint outside the zero-width/bidi-embedding ranges
        // above: bidi isolates, tag characters, and the script-specific
        // format marks. None has a visible glyph in a name, so each is
        // only usable to spoof or hide text.
        for c in [
            '\u{00ad}',  // soft hyphen
            '\u{0600}',  // Arabic number sign
            '\u{0605}',  // Arabic number mark above
            '\u{061c}',  // Arabic letter mark (bidi mark)
            '\u{06dd}',  // Arabic end of ayah
            '\u{070f}',  // Syriac abbreviation mark
            '\u{0890}',  // Arabic pound mark above
            '\u{0891}',  // Arabic piastre mark above
            '\u{08e2}',  // Arabic disputed end of ayah
            '\u{180e}',  // Mongolian vowel separator
            '\u{2066}',  // left-to-right isolate
            '\u{2067}',  // right-to-left isolate
            '\u{2068}',  // first strong isolate
            '\u{2069}',  // pop directional isolate
            '\u{206a}',  // inhibit symmetric swapping (deprecated)
            '\u{206f}',  // nominal digit shapes (deprecated)
            '\u{fff9}',  // interlinear annotation anchor
            '\u{fffb}',  // interlinear annotation terminator
            '\u{110bd}', // Kaithi number sign
            '\u{110cd}', // Kaithi number sign above
            '\u{13430}', // Egyptian hieroglyph vertical joiner
            '\u{1343f}', // Egyptian hieroglyph end walled enclosure
            '\u{1bca0}', // shorthand format letter overlap
            '\u{1bca3}', // shorthand format up step
            '\u{1d173}', // musical symbol begin beam
            '\u{1d17a}', // musical symbol end phrase
            '\u{e0001}', // language tag
            '\u{e0020}', // tag space
            '\u{e0041}', // tag Latin capital letter A
            '\u{e007f}', // cancel tag
        ] {
            assert_eq!(
                validate_name(NameKind::DisplayName, &format!("Sa{c}m")),
                Err(NameRejection::InvalidCharacter),
                "U+{:04X} must be rejected",
                c as u32
            );
        }
        // Ordinary RTL names and emoji presentation selectors are not
        // format characters and stay valid.
        assert_eq!(
            validate_name(NameKind::DisplayName, "ليلى").expect("arabic name"),
            "ليلى"
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "שלום").expect("hebrew name"),
            "שלום"
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "Sam\u{2764}\u{fe0f}").expect("emoji selector"),
            "Sam\u{2764}\u{fe0f}"
        );
    }

    #[test]
    fn normalization_is_canonicalized() {
        // e + combining acute (NFD) becomes é (NFC).
        let decomposed = "Cafe\u{301}";
        assert_eq!(
            validate_name(NameKind::DisplayName, decomposed).expect("nfc"),
            "Café"
        );
    }

    #[test]
    fn mixed_script_spoofs_are_rejected() {
        // Cyrillic А (U+0410) in place of Latin A.
        assert_eq!(
            validate_name(NameKind::DisplayName, "\u{410}dmin"),
            Err(NameRejection::Confusable)
        );
        // Greek ο (U+03BF) in place of Latin o.
        assert_eq!(
            validate_name(NameKind::DisplayName, "B\u{3bf}b"),
            Err(NameRejection::Confusable)
        );
        // Fullwidth Latin (U+FF33).
        assert_eq!(
            validate_name(NameKind::DisplayName, "\u{ff33}am"),
            Err(NameRejection::Confusable)
        );
        // A confusable inside a blocked word is still a spoof first.
        assert_eq!(
            validate_name(NameKind::DisplayName, "fuck\u{430}"),
            Err(NameRejection::Confusable)
        );
    }

    #[test]
    fn blocklist_matches_tokens_leet_and_evasion() {
        assert_eq!(
            validate_name(NameKind::DisplayName, "fuck"),
            Err(NameRejection::BlockedWord)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "f.u.c.k"),
            Err(NameRejection::BlockedWord)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "fvck"),
            Err(NameRejection::BlockedWord)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "sh1t"),
            Err(NameRejection::BlockedWord)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "fuckyou"),
            Err(NameRejection::BlockedWord)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "youfuck"),
            Err(NameRejection::BlockedWord)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "motherfucker"),
            Err(NameRejection::BlockedWord)
        );
    }

    #[test]
    fn accented_and_compatibility_spellings_match_the_lists() {
        // An accented vowel must not break up a blocked or reserved
        // word: the skeleton folds it to its base letter.
        assert_eq!(
            validate_name(NameKind::DisplayName, "f\u{fc}ck"),
            Err(NameRejection::BlockedWord)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "sh\u{ef}t"),
            Err(NameRejection::BlockedWord)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "\u{e0}dmin"),
            Err(NameRejection::ReservedWord)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "adm\u{ef}n"),
            Err(NameRejection::ReservedWord)
        );
        // Compatibility characters fold the same way: mathematical
        // bold, circled letters and the fi ligature.
        assert_eq!(
            validate_name(
                NameKind::DisplayName,
                "\u{1d41a}\u{1d41d}\u{1d426}\u{1d422}\u{1d427}"
            ),
            Err(NameRejection::ReservedWord)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "\u{24d5}\u{24e4}\u{24d2}\u{24da}"),
            Err(NameRejection::BlockedWord)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "of\u{fb01}cial"),
            Err(NameRejection::ReservedWord)
        );
        // Innocent accented and stylized names still pass, stored as
        // written; the fold only affects list matching.
        assert_eq!(
            validate_name(NameKind::DisplayName, "Jos\u{e9}").expect("accented name"),
            "Jos\u{e9}"
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "\u{1d412}\u{1d41a}\u{1d426}")
                .expect("stylized name"),
            "\u{1d412}\u{1d41a}\u{1d426}"
        );
        // The innocent-word exceptions still apply after folding.
        assert_eq!(
            validate_name(NameKind::DisplayName, "Sc\u{fc}nthorpe").expect("folded exception"),
            "Sc\u{fc}nthorpe"
        );
    }

    #[test]
    fn innocent_words_containing_blocked_terms_pass() {
        assert_eq!(
            validate_name(NameKind::TableTitle, "Scunthorpe game night").expect("scunthorpe"),
            "Scunthorpe game night"
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "Dickens").expect("dickens"),
            "Dickens"
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "Dickinson").expect("dickinson"),
            "Dickinson"
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "Cockburn").expect("cockburn"),
            "Cockburn"
        );
        // The exception still covers a longer innocent word built on it.
        assert_eq!(
            validate_name(NameKind::DisplayName, "Dickensian").expect("dickensian"),
            "Dickensian"
        );
    }

    #[test]
    fn innocent_exception_does_not_cover_a_second_blocked_term() {
        // An exception word elsewhere in the name must not exempt a
        // separate, separator-evading occurrence of the blocked term.
        assert_eq!(
            validate_name(NameKind::TableTitle, "Scunthorpe c.u.n.t"),
            Err(NameRejection::BlockedWord)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "Dickens d.i.c.k"),
            Err(NameRejection::BlockedWord)
        );
    }

    #[test]
    fn reserved_words_are_rejected() {
        assert_eq!(
            validate_name(NameKind::DisplayName, "admin"),
            Err(NameRejection::ReservedWord)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "Dekki Support"),
            Err(NameRejection::ReservedWord)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "moderator"),
            Err(NameRejection::ReservedWord)
        );
    }

    #[test]
    fn reserved_separator_evasion_is_rejected() {
        // Separator evasion must not slip a reserved word past the
        // token match: joining consecutive skeleton tokens that spell
        // a reserved word rejects, wherever the run sits.
        for name in [
            "a.d.m.i.n",
            "ad-min",
            "the a.d.m.i.n",
            "s t a f f",
            "sup-port",
            "dek ki",
        ] {
            assert_eq!(
                validate_name(NameKind::DisplayName, name),
                Err(NameRejection::ReservedWord),
                "{name}"
            );
        }
        // Innocent words that merely contain a reserved word as a
        // substring of one token still pass.
        for name in ["Badminton", "Flagstaff", "Supporter", "Systematic"] {
            assert!(validate_name(NameKind::DisplayName, name).is_ok(), "{name}");
        }
    }

    #[test]
    fn repeated_letter_evasion_is_rejected() {
        // Stretching a letter must not break the list match.
        // Stretching a double letter (`niggger`, `assshole`) and
        // stretching both ways at once (`niiiggger`) are caught too.
        // `dekkki` contains `kkk`, so the blocked check wins over the
        // reserved `dekki` it also unstretches to.
        for name in [
            "fuuuck",
            "shiiit",
            "biiitch",
            "niiigger",
            "faaaggot",
            "niggger",
            "assshole",
            "niiiggger",
            "dekkki",
        ] {
            assert_eq!(
                validate_name(NameKind::DisplayName, name),
                Err(NameRejection::BlockedWord),
                "{name}"
            );
        }
        for name in [
            "admiiin",
            "staaaff",
            "suppooort",
            "deeekki",
            "suppport",
            "stafff",
        ] {
            assert_eq!(
                validate_name(NameKind::DisplayName, name),
                Err(NameRejection::ReservedWord),
                "{name}"
            );
        }
        // Entries that are themselves a run still match the plain
        // skeleton.
        assert_eq!(
            validate_name(NameKind::DisplayName, "xxx"),
            Err(NameRejection::BlockedWord)
        );
        assert_eq!(
            validate_name(NameKind::DisplayName, "kkk"),
            Err(NameRejection::BlockedWord)
        );
        // Ordinary double letters and innocent stretched names pass,
        // stored as written; the exceptions still apply.
        for name in ["Bookkeeper", "Mississippi", "Saaam", "Niger", "Scunthorpe"] {
            assert_eq!(
                validate_name(NameKind::DisplayName, name).expect(name),
                name
            );
        }
    }

    #[test]
    fn digit_insertion_evasion_is_rejected() {
        // Digits with no leet letter (`2`, `6`, `9`) are separators in
        // the skeleton, so inserting one into a listed word, or
        // appending one to a reserved word, does not break the match.
        // Compatibility digits fold the same way (superscript two).
        for name in ["f2uck", "f6uck", "f9uck", "sh2it", "f\u{b2}uck"] {
            assert_eq!(
                validate_name(NameKind::DisplayName, name),
                Err(NameRejection::BlockedWord),
                "{name}"
            );
        }
        for name in [
            "adm2in", "st6aff", "sup9port", "admin2", "dekki6", "support9", "system2",
        ] {
            assert_eq!(
                validate_name(NameKind::DisplayName, name),
                Err(NameRejection::ReservedWord),
                "{name}"
            );
        }
        // Ordinary names with digits pass, stored as written; the
        // innocent-word exceptions still apply across a digit.
        for name in ["Player2", "Route66", "Catch22", "B2B", "Scun2thorpe"] {
            assert_eq!(
                validate_name(NameKind::DisplayName, name).expect(name),
                name
            );
        }
        assert_eq!(
            validate_name(NameKind::TableTitle, "Holdem 2/5 night").expect("stakes"),
            "Holdem 2/5 night"
        );
    }

    #[test]
    fn non_decomposing_latin_spellings_match_the_lists() {
        // Latin letters with no NFKD decomposition fold to their
        // conventional transliteration, so substituting one for the
        // letter(s) it stands for does not break the list match.
        // Uppercase forms fold through lowercase first.
        for name in [
            "a\u{df}hole", // ß for ss
            "pu\u{df}y",
            "p\u{f8}rn", // ø for o
            "wh\u{f8}re",
            "\u{111}ick",  // đ for d
            "s\u{142}ut",  // ł for l
            "b\u{131}tch", // dotless ı for i
            "sh\u{131}t",
            "bi\u{167}ch", // ŧ for t
            "w\u{127}ore", // ħ for h
            "cu\u{14b}t",  // ŋ for n
            "\u{192}uck",  // ƒ for f
            "A\u{1e9e}HOLE",
            "P\u{d8}RN",
        ] {
            assert_eq!(
                validate_name(NameKind::DisplayName, name),
                Err(NameRejection::BlockedWord),
                "{name}"
            );
        }
        for name in [
            "a\u{f0}min", // ð for d
            "adm\u{131}n",
            "s\u{167}aff",
            "supp\u{f8}rt",
        ] {
            assert_eq!(
                validate_name(NameKind::DisplayName, name),
                Err(NameRejection::ReservedWord),
                "{name}"
            );
        }
        // Innocent names using those letters pass, stored as written.
        for name in ["Bj\u{f8}rn", "\u{141}ukasz", "Wei\u{df}", "S\u{f8}ren"] {
            assert_eq!(
                validate_name(NameKind::DisplayName, name).expect(name),
                name
            );
        }
    }

    #[test]
    fn rejection_codes_are_stable() {
        assert_eq!(NameRejection::Empty.code(), "empty");
        assert_eq!(NameRejection::TooLong { max: 32 }.code(), "too_long");
        assert_eq!(NameRejection::InvalidCharacter.code(), "invalid_character");
        assert_eq!(NameRejection::Confusable.code(), "confusable");
        assert_eq!(NameRejection::BlockedWord.code(), "blocked_word");
        assert_eq!(NameRejection::ReservedWord.code(), "reserved_word");
    }
}
