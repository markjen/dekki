use std::fmt;

/// An eight-character Crockford code. Formatting with `Debug` conceals it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct InviteCode([u8; 8]);

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

impl InviteCode {
    /// Encode 40 bits drawn from the caller's cryptographic random source.
    #[must_use]
    pub fn from_entropy(bytes: [u8; 5]) -> Self {
        let value = u64::from_be_bytes([0, 0, 0, bytes[0], bytes[1], bytes[2], bytes[3], bytes[4]]);
        Self(std::array::from_fn(|i| {
            ALPHABET[((value >> (35 - 5 * i)) & 31) as usize]
        }))
    }

    /// Normalize case, ASCII whitespace, hyphens and Crockford aliases.
    /// Refuses non-ASCII text, invalid characters and the wrong length.
    #[must_use]
    pub fn parse(input: &str) -> Option<Self> {
        let mut result = [0; 8];
        let mut next = result.iter_mut();
        for byte in input.bytes() {
            if byte == b'-' || byte.is_ascii_whitespace() {
                continue;
            }
            let normalized = match byte.to_ascii_uppercase() {
                b'O' => b'0',
                b'I' | b'L' => b'1',
                other if ALPHABET.contains(&other) => other,
                _ => return None,
            };
            *next.next()? = normalized;
        }
        next.next().is_none().then_some(Self(result))
    }

    /// Canonical bytes for the keyed index and envelope encryption.
    #[must_use]
    pub const fn normalized(&self) -> &[u8; 8] {
        &self.0
    }

    /// Format for an authorized share sheet. Never log the result.
    #[must_use]
    pub fn for_sharing(&self) -> String {
        let mut text = String::with_capacity(9);
        for (index, byte) in self.0.into_iter().enumerate() {
            if index == 4 {
                text.push('-');
            }
            text.push(char::from(byte));
        }
        text
    }
}

impl fmt::Debug for InviteCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("InviteCode([redacted])")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_crockford_aliases_and_redacts_debug() {
        let code = InviteCode::parse(" oliz- 2abY ").unwrap();
        assert_eq!(code.normalized(), b"011Z2ABY");
        assert_eq!(code.for_sharing(), "011Z-2ABY");
        assert_eq!(format!("{code:?}"), "InviteCode([redacted])");
        for invalid in ["0123", "0123-45678", "0123-456U", "0123-456Ａ"] {
            assert!(InviteCode::parse(invalid).is_none());
        }
    }

    #[test]
    fn covers_all_forty_entropy_bits() {
        assert_eq!(InviteCode::from_entropy([0; 5]).normalized(), b"00000000");
        assert_eq!(InviteCode::from_entropy([255; 5]).normalized(), b"ZZZZZZZZ");
    }
}
