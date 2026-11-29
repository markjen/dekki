//! The length-prefixed transport framing for the Nearby protobuf envelope.

mod dispatch;
mod reassembly;
mod session;
mod wire;

pub use dispatch::{Dispatch, WireSession};
pub use reassembly::{MAX_MESSAGE_BYTES, Reassembler, ReassemblyError};
pub use session::{Session, SessionError};
pub use wire::{DecodedEnvelope, WireError, decode_envelope, encode_envelope};

/// Maximum envelope size, excluding the four-byte length prefix.
pub const MAX_FRAME_BYTES: usize = 64 * 1024;
const PREFIX_BYTES: usize = 4;

/// A frame declared a payload outside the supported size range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidFrameLength;

/// One complete frame and the bytes that follow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedFrame<'a> {
    /// Serialized envelope bytes.
    pub payload: &'a [u8],
    /// Unconsumed bytes, which may begin another frame.
    pub remainder: &'a [u8],
}

/// Prefix a serialized envelope with its four-byte big-endian length.
///
/// # Errors
/// Returns [`InvalidFrameLength`] for an empty or oversized envelope.
pub fn encode(payload: &[u8]) -> Result<Vec<u8>, InvalidFrameLength> {
    if !(1..=MAX_FRAME_BYTES).contains(&payload.len()) {
        return Err(InvalidFrameLength);
    }
    let length = u32::try_from(payload.len()).map_err(|_| InvalidFrameLength)?;
    let mut frame = Vec::with_capacity(PREFIX_BYTES + payload.len());
    frame.extend_from_slice(&length.to_be_bytes());
    frame.extend_from_slice(payload);
    Ok(frame)
}

/// Read one frame from a stream prefix, borrowing the envelope and remainder.
/// `Ok(None)` means the caller needs more bytes. A message-based transport
/// must also require an empty remainder and reject incomplete frames.
///
/// # Errors
/// Returns [`InvalidFrameLength`] as soon as a complete prefix declares an
/// empty or oversized frame, even if the envelope bytes have not arrived.
pub fn decode(input: &[u8]) -> Result<Option<DecodedFrame<'_>>, InvalidFrameLength> {
    let Some((prefix, body)) = input.split_first_chunk::<PREFIX_BYTES>() else {
        return Ok(None);
    };
    let length = usize::try_from(u32::from_be_bytes(*prefix)).map_err(|_| InvalidFrameLength)?;
    if !(1..=MAX_FRAME_BYTES).contains(&length) {
        return Err(InvalidFrameLength);
    }
    Ok(body
        .split_at_checked(length)
        .map(|(payload, remainder)| DecodedFrame { payload, remainder }))
}

#[cfg(test)]
mod tests {
    use super::{MAX_FRAME_BYTES, decode, encode};
    use proptest::prelude::*;

    const GOLDEN: &[u8] = include_bytes!("vectors/three-byte-frame.bin");

    #[test]
    fn reads_the_shared_vector() {
        assert_eq!(encode(&[8, 150, 1]).unwrap(), GOLDEN);
        let decoded = decode(GOLDEN).unwrap().unwrap();
        assert_eq!(decoded.payload, &[8, 150, 1]);
        assert!(decoded.remainder.is_empty());
        for end in 0..GOLDEN.len() {
            assert_eq!(decode(&GOLDEN[..end]).unwrap(), None);
        }
        let stream = [GOLDEN, GOLDEN].concat();
        let decoded = decode(&stream).unwrap().unwrap();
        assert_eq!(decoded.payload, &[8, 150, 1]);
        assert_eq!(decoded.remainder, GOLDEN);
    }

    #[test]
    fn validates_length_before_reading_a_body() {
        assert!(decode(&[0; 4]).is_err());
        assert!(decode(&[0, 1, 0, 1]).is_err());
        let max = vec![0; MAX_FRAME_BYTES];
        assert_eq!(
            decode(&encode(&max).unwrap()).unwrap().unwrap().payload,
            max
        );
        assert!(encode(&[0; MAX_FRAME_BYTES + 1]).is_err());
    }

    proptest! {
        #[test]
        fn accepts_arbitrary_input_without_panicking(input in prop::collection::vec(any::<u8>(), 0..1024)) {
            if let Ok(Some(frame)) = decode(&input) {
                prop_assert_eq!(encode(frame.payload).unwrap().len() + frame.remainder.len(), input.len());
            }
        }
    }
}
