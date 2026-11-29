use dekki_proto::nearby::{Chunk, ChunkKind, Envelope, HelloAck, Pong, envelope::Body};

use super::{Session, SessionError};

/// What the transport should do after accepting an envelope.
#[derive(Debug, PartialEq)]
pub enum Dispatch {
    /// Acknowledge or answer a keepalive. Call `ack_sent` after sending a hello acknowledgement.
    Reply(Body),
    /// Deliver an application message, keepalive acknowledgement, or terminal error.
    Deliver(Body),
    /// Nothing to deliver yet.
    Pending,
}

/// Connects decoded protobuf envelopes to negotiation and reassembly.
/// Create only after pairing authenticates the connection. Close on any error.
#[derive(Debug)]
pub struct WireSession<'a> {
    session: Session<'a, (u64, ChunkKind)>,
    host: bool,
    method: String,
}

impl<'a> WireSession<'a> {
    /// Receive a client hello on an authenticated transport.
    #[must_use]
    pub fn host(supported: &'a [u32]) -> Self {
        Self {
            session: Session::host(supported),
            host: true,
            method: String::new(),
        }
    }

    /// Receive an acknowledgement after sending a hello.
    #[must_use]
    pub fn client(offered: &'a [u32]) -> Self {
        Self {
            session: Session::client(offered),
            host: false,
            method: String::new(),
        }
    }

    /// Mark a host acknowledgement as sent.
    /// # Errors
    /// Refuses acknowledgement in any other state.
    pub fn ack_sent(&mut self) -> Result<(), SessionError> {
        self.session.ack_sent()
    }

    /// Route a decoded envelope. Delivered chunks carry the complete logical payload.
    /// # Errors
    /// Refuses invalid bodies, unexpected traffic, and invalid chunk sequences.
    pub fn receive(&mut self, envelope: Envelope) -> Result<Dispatch, SessionError> {
        match envelope.body.ok_or(SessionError::UnexpectedMessage)? {
            Body::Hello(hello) => {
                let version = self.session.accept_hello(&hello.versions)?;
                Ok(Dispatch::Reply(Body::HelloAck(HelloAck { version })))
            }
            Body::HelloAck(ack) => {
                self.session.accept_ack(ack.version)?;
                Ok(Dispatch::Pending)
            }
            Body::Chunk(chunk) => self.receive_chunk(chunk),
            Body::Ping(ping) if self.session.version().is_some() && ping.nonce != 0 => {
                Ok(Dispatch::Reply(Body::Pong(Pong { nonce: ping.nonce })))
            }
            Body::Pong(pong) if self.session.version().is_some() && pong.nonce != 0 => {
                Ok(Dispatch::Deliver(Body::Pong(pong)))
            }
            Body::ConnectionError(error) if (1..=16).contains(&error.code) => {
                Ok(Dispatch::Deliver(Body::ConnectionError(error)))
            }
            _ => Err(SessionError::UnexpectedMessage),
        }
    }

    fn receive_chunk(&mut self, mut chunk: Chunk) -> Result<Dispatch, SessionError> {
        let kind = ChunkKind::try_from(chunk.kind).map_err(|_| SessionError::UnexpectedMessage)?;
        let request = kind == ChunkKind::Request;
        let needs_method = request && chunk.index == 0;
        let has_method = !chunk.method.is_empty();
        if chunk.correlation_id == 0
            || kind == ChunkKind::Unspecified
            || request != self.host
            || needs_method != has_method
        {
            return Err(SessionError::UnexpectedMessage);
        }
        let payload = self.session.receive_chunk(
            (chunk.correlation_id, kind),
            chunk.index,
            chunk.final_chunk,
            &chunk.payload,
        )?;
        if chunk.index == 0 {
            self.method = std::mem::take(&mut chunk.method);
        }
        let Some(payload) = payload else {
            return Ok(Dispatch::Pending);
        };
        chunk.index = 0;
        chunk.method = std::mem::take(&mut self.method);
        chunk.payload = payload;
        Ok(Dispatch::Deliver(Body::Chunk(chunk)))
    }
}

#[cfg(test)]
mod tests {
    use super::{Dispatch, WireSession};
    use dekki_proto::nearby::{Chunk, ChunkKind, Envelope, Hello, HelloAck, envelope::Body};

    #[test]
    fn dispatches_a_chunked_request_after_acknowledging_hello() {
        let mut session = WireSession::host(&[1]);
        let envelope = |body| Envelope { body: Some(body) };
        let request = |index, final_chunk, method: &str, payload: &[u8]| Chunk {
            correlation_id: 1,
            kind: ChunkKind::Request as i32,
            index,
            final_chunk,
            method: method.into(),
            payload: payload.into(),
        };
        assert!(
            session
                .receive(envelope(Body::Chunk(request(
                    0,
                    true,
                    "ApplyCommand",
                    b"a"
                ))))
                .is_err()
        );
        assert_eq!(
            session.receive(envelope(Body::Hello(Hello { versions: vec![1] }))),
            Ok(Dispatch::Reply(Body::HelloAck(HelloAck { version: 1 })))
        );
        session.ack_sent().unwrap();
        assert_eq!(
            session.receive(envelope(Body::Chunk(request(
                0,
                false,
                "ApplyCommand",
                b"a"
            )))),
            Ok(Dispatch::Pending)
        );
        assert_eq!(
            session.receive(envelope(Body::Chunk(request(1, true, "", b"b")))),
            Ok(Dispatch::Deliver(Body::Chunk(request(
                0,
                true,
                "ApplyCommand",
                b"ab"
            ))))
        );
    }
}
