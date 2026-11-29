use dekki_proto::{nearby::Envelope, prost::Message};

use super::{MAX_FRAME_BYTES, decode, encode};

/// A frame size or protobuf body failed validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireError {
    /// The declared or serialized frame size is outside the allowed range.
    InvalidFrameLength,
    /// The frame is not a valid envelope with a recognized body.
    InvalidEnvelope,
}

/// One decoded protobuf envelope and the bytes that follow its frame.
#[derive(Debug, PartialEq)]
pub struct DecodedEnvelope<'a> {
    /// The decoded Nearby envelope.
    pub envelope: Envelope,
    /// Remaining bytes from the stream.
    pub remainder: &'a [u8],
}

/// Serialize an envelope and prefix its frame length.
///
/// # Errors
/// Refuses missing bodies or oversized frames.
pub fn encode_envelope(envelope: &Envelope) -> Result<Vec<u8>, WireError> {
    if envelope.body.is_none() {
        return Err(WireError::InvalidEnvelope);
    }
    if envelope.encoded_len() > MAX_FRAME_BYTES {
        return Err(WireError::InvalidFrameLength);
    }
    encode(&envelope.encode_to_vec()).map_err(|_| WireError::InvalidFrameLength)
}

/// Read one protobuf envelope from a stream prefix.
///
/// # Errors
/// Refuses invalid sizes, malformed protobuf, or an absent or unrecognized body.
pub fn decode_envelope(input: &[u8]) -> Result<Option<DecodedEnvelope<'_>>, WireError> {
    let Some(frame) = decode(input).map_err(|_| WireError::InvalidFrameLength)? else {
        return Ok(None);
    };
    let envelope = Envelope::decode(frame.payload).map_err(|_| WireError::InvalidEnvelope)?;
    if envelope.body.is_none() {
        return Err(WireError::InvalidEnvelope);
    }
    Ok(Some(DecodedEnvelope {
        envelope,
        remainder: frame.remainder,
    }))
}

#[cfg(test)]
mod tests {
    use super::{Envelope, WireError, decode_envelope, encode_envelope};
    use dekki_proto::nearby::{Hello, envelope::Body};

    #[test]
    fn round_trips_the_shared_hello_vector() {
        let expected = Envelope {
            body: Some(Body::Hello(Hello { versions: vec![1] })),
        };
        let golden = include_bytes!("vectors/hello-v1.bin");
        assert_eq!(encode_envelope(&expected).unwrap(), golden);
        let frame = decode_envelope(golden).unwrap().unwrap();
        assert_eq!(frame.envelope, expected);
        assert!(frame.remainder.is_empty());
        assert_eq!(decode_envelope(&golden[..golden.len() - 1]).unwrap(), None);
    }

    #[test]
    fn refuses_an_envelope_without_a_body() {
        assert_eq!(
            encode_envelope(&Envelope::default()),
            Err(WireError::InvalidEnvelope)
        );
    }
}
