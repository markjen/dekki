//! Version negotiation and admission of application chunks after pairing.

use super::{Reassembler, ReassemblyError};

/// Why a decoded envelope could not be accepted on this connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionError {
    /// A message arrived in the wrong role or handshake state.
    UnexpectedMessage,
    /// A mutually supported version could not be negotiated.
    UnsupportedVersion,
    /// A chunk violated the reassembly contract.
    Reassembly(ReassemblyError),
}

#[derive(Debug)]
enum State<'a> {
    AwaitHello(&'a [u32]),
    AwaitAck(&'a [u32]),
    SendAck(u32),
    Ready(u32),
}

/// Inbound session state for an authenticated Nearby connection.
///
/// Construct only after pairing authenticates the peer. On an error the
/// transport closes the session rather than attempting to continue it.
#[derive(Debug)]
pub struct Session<'a, K> {
    state: State<'a>,
    inbound: Reassembler<K>,
}

impl<'a, K: Eq> Session<'a, K> {
    /// Start the host side, awaiting a `Hello` from the client.
    #[must_use]
    pub fn host(supported: &'a [u32]) -> Self {
        Self {
            state: State::AwaitHello(supported),
            inbound: Reassembler::default(),
        }
    }

    /// Start the client side after sending a `Hello` with `offered` versions.
    #[must_use]
    pub fn client(offered: &'a [u32]) -> Self {
        Self {
            state: State::AwaitAck(offered),
            inbound: Reassembler::default(),
        }
    }

    /// Select the highest common nonzero version to send in `HelloAck`.
    ///
    /// # Errors
    /// Refuses a second or unexpected hello or a list with no common version.
    pub fn accept_hello(&mut self, offered: &[u32]) -> Result<u32, SessionError> {
        let State::AwaitHello(supported) = self.state else {
            return Err(SessionError::UnexpectedMessage);
        };
        let version = offered
            .iter()
            .copied()
            .filter(|version| *version != 0 && supported.contains(version))
            .max()
            .ok_or(SessionError::UnsupportedVersion)?;
        self.state = State::SendAck(version);
        Ok(version)
    }

    /// Mark the host acknowledgement as sent.
    ///
    /// # Errors
    /// Refuses when there is no acknowledgement waiting to be sent.
    pub fn ack_sent(&mut self) -> Result<(), SessionError> {
        let State::SendAck(version) = self.state else {
            return Err(SessionError::UnexpectedMessage);
        };
        self.state = State::Ready(version);
        Ok(())
    }

    /// Accept the version selected by the host.
    ///
    /// # Errors
    /// Refuses unexpected acknowledgements and versions the client did not offer.
    pub fn accept_ack(&mut self, selected: u32) -> Result<(), SessionError> {
        let State::AwaitAck(offered) = self.state else {
            return Err(SessionError::UnexpectedMessage);
        };
        if selected == 0 || !offered.contains(&selected) {
            return Err(SessionError::UnsupportedVersion);
        }
        self.state = State::Ready(selected);
        Ok(())
    }

    /// The agreed version once negotiation succeeds.
    #[must_use]
    pub const fn version(&self) -> Option<u32> {
        match self.state {
            State::Ready(version) => Some(version),
            _ => None,
        }
    }

    /// Receive an application chunk. The key includes its correlation ID and kind.
    /// The host must send its acknowledgement before accepting application chunks.
    ///
    /// # Errors
    /// Refuses pre-negotiation traffic and invalid chunk sequences.
    pub fn receive_chunk(
        &mut self,
        key: K,
        index: u32,
        is_final: bool,
        payload: &[u8],
    ) -> Result<Option<Vec<u8>>, SessionError> {
        if self.version().is_none() {
            return Err(SessionError::UnexpectedMessage);
        }
        self.inbound
            .push(key, index, is_final, payload)
            .map_err(SessionError::Reassembly)
    }
}

#[cfg(test)]
mod tests {
    use super::{Session, SessionError};

    #[test]
    fn negotiates_highest_common_version_and_then_accepts_a_message() {
        let mut host = Session::host(&[2, 1, 4]);
        let mut client = Session::<u64>::client(&[3, 2, 1]);
        assert_eq!(
            host.receive_chunk(1, 0, true, b"early"),
            Err(SessionError::UnexpectedMessage)
        );
        let selected = host.accept_hello(&[3, 2, 1]).unwrap();
        assert_eq!(selected, 2);
        assert_eq!(
            host.receive_chunk(1, 0, true, b"early"),
            Err(SessionError::UnexpectedMessage)
        );
        host.ack_sent().unwrap();
        client.accept_ack(selected).unwrap();
        assert_eq!(client.version(), Some(2));
        assert_eq!(
            host.receive_chunk(1, 0, true, b"request"),
            Ok(Some(b"request".to_vec()))
        );
        assert_eq!(
            host.accept_hello(&[2]),
            Err(SessionError::UnexpectedMessage)
        );
    }

    #[test]
    fn refuses_wrong_role_and_unsupported_versions() {
        let mut host = Session::<u64>::host(&[0, 1]);
        let mut client = Session::<u64>::client(&[1]);
        assert_eq!(host.accept_ack(1), Err(SessionError::UnexpectedMessage));
        assert_eq!(
            host.accept_hello(&[0, 3]),
            Err(SessionError::UnsupportedVersion)
        );
        assert_eq!(
            client.accept_hello(&[1]),
            Err(SessionError::UnexpectedMessage)
        );
        assert_eq!(client.accept_ack(2), Err(SessionError::UnsupportedVersion));
        assert_eq!(host.version(), None);
        assert_eq!(client.version(), None);
    }
}
