//! Bounded history pagination: page sizes and opaque cursor tokens.
//!
//! History lists (`ListHands`, `GetHand`, `ListChipEntries`) page by
//! cursor, never by offset: a token names the last cursor delivered, and
//! the next page continues after it (ascending event order) or before it
//! (newest-first lists). Tokens are opaque to clients; a malformed token
//! is `INVALID_ARGUMENT`, never a silent restart.

/// Default history page size (`history.proto`: default 50).
pub const DEFAULT_HISTORY_PAGE_SIZE: u32 = 50;
/// Largest history page size (`history.proto`: maximum 100).
pub const MAX_HISTORY_PAGE_SIZE: u32 = 100;

/// Clamp a requested history page size: 0 (or absent) means the default,
/// anything above the maximum is clamped to it.
#[must_use]
pub const fn clamp_page_size(requested: u32) -> u32 {
    match requested {
        0 => DEFAULT_HISTORY_PAGE_SIZE,
        n if n > MAX_HISTORY_PAGE_SIZE => MAX_HISTORY_PAGE_SIZE,
        n => n,
    }
}

/// Encode one cursor as an opaque page token: `v1-` plus 16 lowercase hex
/// digits of the big-endian cursor.
#[must_use]
pub fn encode_cursor_token(cursor: u64) -> String {
    format!("v1-{cursor:016x}")
}

/// Decode a page token back to its cursor, or `None` when the token is
/// malformed. An empty token is not a token: callers treat it as the first
/// page before calling this.
#[must_use]
pub fn decode_cursor_token(token: &str) -> Option<u64> {
    let hex = token.strip_prefix("v1-")?;
    if hex.len() != 16 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u64::from_str_radix(hex, 16).ok()
}

/// Take one page from `items`, already in delivery order.
///
/// `after` is the exclusive cursor bound from the previous page's token
/// (`None` for the first page). Ascending pages keep cursors greater than
/// the bound; descending (newest-first) pages keep cursors smaller than
/// it. Returns the page and the token for the following page, or an empty
/// token when this page ends the list.
#[must_use]
pub fn page<'a, T>(
    items: &'a [T],
    cursor_of: impl Fn(&T) -> u64,
    after: Option<u64>,
    descending: bool,
    page_size: u32,
) -> (Vec<&'a T>, String) {
    let mut rest = items.iter().filter(|item| {
        let cursor = cursor_of(item);
        match after {
            None => true,
            Some(bound) => {
                if descending {
                    cursor < bound
                } else {
                    cursor > bound
                }
            }
        }
    });
    let page: Vec<&'a T> = rest.by_ref().take(page_size as usize).collect();
    let next = if rest.next().is_some() {
        page.last()
            .map(|item| encode_cursor_token(cursor_of(item)))
            .unwrap_or_default()
    } else {
        String::new()
    };
    (page, next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_size_defaults_and_clamps() {
        assert_eq!(clamp_page_size(0), 50);
        assert_eq!(clamp_page_size(7), 7);
        assert_eq!(clamp_page_size(100), 100);
        assert_eq!(clamp_page_size(101), 100);
        assert_eq!(clamp_page_size(u32::MAX), 100);
    }

    #[test]
    fn cursor_tokens_round_trip() {
        for cursor in [0, 1, 42, u64::MAX] {
            let token = encode_cursor_token(cursor);
            assert_eq!(decode_cursor_token(&token), Some(cursor));
        }
    }

    #[test]
    fn malformed_tokens_are_rejected() {
        for token in [
            "",
            "v1-",
            "v1-1",
            "v1-000000000000000g",
            "v1-00000000000000001",
            "v2-0000000000000001",
            "42",
        ] {
            assert_eq!(decode_cursor_token(token), None, "{token}");
        }
    }

    #[test]
    fn ascending_pages_continue_after_the_token() {
        let items: Vec<u64> = vec![1, 2, 3, 4, 5];
        let (first, next) = page(&items, |c| *c, None, false, 2);
        assert_eq!(first, vec![&1, &2]);
        let bound = decode_cursor_token(&next).expect("a next token");
        assert_eq!(bound, 2);
        let (second, next) = page(&items, |c| *c, Some(bound), false, 2);
        assert_eq!(second, vec![&3, &4]);
        let bound = decode_cursor_token(&next).expect("a next token");
        let (third, next) = page(&items, |c| *c, Some(bound), false, 2);
        assert_eq!(third, vec![&5]);
        assert_eq!(next, "");
    }

    #[test]
    fn exact_page_boundary_ends_the_list() {
        let items: Vec<u64> = vec![1, 2, 3, 4];
        let (first, next) = page(&items, |c| *c, None, false, 2);
        assert_eq!(first, vec![&1, &2]);
        assert!(!next.is_empty());
        let bound = decode_cursor_token(&next).expect("a next token");
        let (second, next) = page(&items, |c| *c, Some(bound), false, 2);
        assert_eq!(second, vec![&3, &4]);
        assert_eq!(next, "", "an exact final page has no next token");
    }

    #[test]
    fn descending_pages_continue_before_the_token() {
        // Newest first: cursors 5, 4, 3, 2, 1.
        let items: Vec<u64> = vec![5, 4, 3, 2, 1];
        let (first, next) = page(&items, |c| *c, None, true, 2);
        assert_eq!(first, vec![&5, &4]);
        let bound = decode_cursor_token(&next).expect("a next token");
        assert_eq!(bound, 4);
        let (second, next) = page(&items, |c| *c, Some(bound), true, 2);
        assert_eq!(second, vec![&3, &2]);
        let bound = decode_cursor_token(&next).expect("a next token");
        let (third, next) = page(&items, |c| *c, Some(bound), true, 2);
        assert_eq!(third, vec![&1]);
        assert_eq!(next, "");
    }
}
