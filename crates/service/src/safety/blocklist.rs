//! Word lists for name validation (#71).
//!
//! All entries are matched against the leetspeak skeleton of a name (see
//! [`crate::safety::names`]), so `BLOCKED_WORDS` are stored in their plain
//! lowercase form. The lists are a seed: ops extend them through the
//! reports runbook ([`docs/runbooks/reports.md`](../../../docs/runbooks/reports.md))
//! when a new term shows up in the report queue.
//!
//! Matching is deliberately conservative about innocent words: a blocked
//! term matches a whole token, or anywhere in the compacted skeleton
//! (which catches separator evasion such as `f.u.c.k` and concatenation
//! such as `motherfucker`). [`COMPACTED_EXCEPTIONS`] exempts the known
//! false positives where a blocked term sits inside an innocent word.

/// Terms that may not appear in a display name or table title.
///
/// Kept short on purpose: the seed covers common English profanity, slurs
/// and extremist terms. Ops extend it from the report queue; see the
/// runbook.
pub const BLOCKED_WORDS: &[&str] = &[
    "arsehole",
    "asshole",
    "bastard",
    "bitch",
    "bollocks",
    "chink",
    "cock",
    "cunt",
    "dick",
    "dyke",
    "faggot",
    "fuck",
    "gook",
    "hitler",
    "isis",
    "kike",
    "kkk",
    "nazi",
    "nigga",
    "nigger",
    "porn",
    "pussy",
    "raghead",
    "retard",
    "shit",
    "slut",
    "spic",
    "towelhead",
    "tranny",
    "wank",
    "wetback",
    "whore",
    "xxx",
];

/// Words a display name may not impersonate: the product, its staff roles
/// and generic authority names. A token match rejects, so `admin` blocks
/// both `admin` and `the admin`, while `administrator` is covered by its
/// own entry. Consecutive tokens that join to spell a reserved word also
/// reject (`a.d.m.i.n`, `ad-min`); a reserved word buried inside one
/// innocent token (`badminton`) does not.
pub const RESERVED_WORDS: &[&str] = &[
    "admin",
    "administrator",
    "dekki",
    "moderator",
    "official",
    "staff",
    "support",
    "system",
];

/// Innocent words that contain a blocked term (`scunthorpe` contains
/// `cunt`, `dickens` and `dickinson` contain `dick`, `cockburn` contains
/// `cock`). A compacted-skeleton match is ignored when the matched term
/// sits inside one of these words.
pub const COMPACTED_EXCEPTIONS: &[&str] = &["cockburn", "dickens", "dickinson", "scunthorpe"];
