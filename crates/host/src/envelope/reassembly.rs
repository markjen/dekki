//! Ordered reassembly of decoded Nearby chunks.

use super::MAX_FRAME_BYTES;

/// Maximum logical payload after reassembly.
pub const MAX_MESSAGE_BYTES: usize = 1024 * 1024;

/// A chunk violated its message bounds or sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReassemblyError {
    /// The index or message key did not match the expected continuation.
    UnexpectedChunk,
    /// The chunk or accumulated payload exceeded its byte limit.
    TooLarge,
    /// Only a complete single-frame message may have an empty payload.
    EmptyChunk,
}

#[derive(Debug)]
struct Partial<K> {
    key: K,
    next_index: u32,
    payload: Vec<u8>,
}

/// Accumulates one logical message in one direction of a Nearby connection.
/// The key must include its correlation ID and message kind.
#[derive(Debug)]
pub struct Reassembler<K> {
    partial: Option<Partial<K>>,
}

impl<K> Default for Reassembler<K> {
    fn default() -> Self {
        Self { partial: None }
    }
}

impl<K: Eq> Reassembler<K> {
    /// Accept one validated envelope's payload and return the complete message, if ready.
    ///
    /// # Errors
    /// An error discards the partial message. The transport must close on an
    /// invalid sequence and create a fresh reassembler on reconnect.
    pub fn push(
        &mut self,
        key: K,
        index: u32,
        is_final: bool,
        payload: &[u8],
    ) -> Result<Option<Vec<u8>>, ReassemblyError> {
        let mut message = match self.partial.take() {
            Some(message) if message.key == key && message.next_index == index => message,
            None if index == 0 => Partial {
                key,
                next_index: 0,
                payload: Vec::new(),
            },
            _ => return Err(ReassemblyError::UnexpectedChunk),
        };
        if payload.is_empty() && !(is_final && index == 0) {
            return Err(ReassemblyError::EmptyChunk);
        }
        if payload.len() > MAX_FRAME_BYTES
            || payload.len() > MAX_MESSAGE_BYTES - message.payload.len()
        {
            return Err(ReassemblyError::TooLarge);
        }
        message.payload.extend_from_slice(payload);
        if is_final {
            return Ok(Some(message.payload));
        }
        // Every partial chunk has at least one byte, so the byte bound also bounds the index.
        message.next_index += 1;
        self.partial = Some(message);
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_FRAME_BYTES, MAX_MESSAGE_BYTES, Reassembler, ReassemblyError};

    #[test]
    fn completes_messages_in_order_and_allows_empty_unary_payloads() {
        let mut input = Reassembler::default();
        assert_eq!(input.push((1, "request"), 0, false, b"one"), Ok(None));
        assert_eq!(
            input.push((1, "request"), 1, true, b"two"),
            Ok(Some(b"onetwo".to_vec()))
        );
        assert_eq!(
            input.push((2, "request"), 0, true, b""),
            Ok(Some(Vec::new()))
        );
    }

    #[test]
    fn rejects_interleaving_and_discards_partial_data() {
        let mut input = Reassembler::default();
        for (key, index) in [
            ((1, "response"), 1),
            ((2, "request"), 1),
            ((1, "request"), 2),
        ] {
            assert_eq!(input.push((1, "request"), 0, false, b"one"), Ok(None));
            assert_eq!(
                input.push(key, index, true, b"two"),
                Err(ReassemblyError::UnexpectedChunk)
            );
        }
        assert_eq!(
            input.push((1, "request"), 0, false, b""),
            Err(ReassemblyError::EmptyChunk)
        );
        assert_eq!(
            input.push((1, "request"), 0, true, b"new"),
            Ok(Some(b"new".to_vec()))
        );
    }

    #[test]
    fn checks_the_total_before_append() {
        let mut input = Reassembler::default();
        let chunk = vec![0; MAX_FRAME_BYTES];
        let count = u32::try_from(MAX_MESSAGE_BYTES / MAX_FRAME_BYTES).unwrap();
        for index in 0..count {
            assert_eq!(input.push(1, index, false, &chunk), Ok(None));
        }
        assert_eq!(
            input.push(1, count, true, b"x"),
            Err(ReassemblyError::TooLarge)
        );
        for index in 0..count - 1 {
            assert_eq!(input.push(1, index, false, &chunk), Ok(None));
        }
        assert_eq!(
            input
                .push(1, count - 1, true, &chunk)
                .unwrap()
                .unwrap()
                .len(),
            MAX_MESSAGE_BYTES
        );
    }
}
