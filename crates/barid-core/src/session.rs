//! The transfer state machine: the states a session moves through, and which
//! moves are allowed.
//!
//! `connection-lifecycle.md` gives a sender view and a receiver view. This module
//! implements both as explicit enums with one transition function each, so an
//! illegal move is a rejected event rather than a bug somewhere else.
//!
//! Two states are added to the document's lists because the protocol needs them
//! and the documents have no name for them:
//!
//! * `Accepted` on the receiver: the window between sending `OFFER_ACK` and
//!   receiving `BEGIN` (§6.3, §6.4). The documents jump from "offer pending" to
//!   "receiving", which leaves no state in which data must still be refused.
//! * `Cancelled` on the receiver: `CANCEL` may be sent by either side at any
//!   point (§7.4), but the receiver's documented state list has no cancelled
//!   state.
//!
//! Both are recorded in the crate README.

use crate::error::{Error, Result};
use crate::integrity::Digest;

/// Sender-side states, from `connection-lifecycle.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SenderState {
    /// A manifest is being assembled. Nothing has been sent.
    Drafting,
    /// `OFFER` sent, waiting for `OFFER_ACK` or `REJECT`.
    Offering,
    /// Files are streaming.
    Active,
    /// Streaming stopped, receiver state intact.
    Paused,
    /// All bytes sent, waiting for the last `FILE_RESULT` and `SESSION_ACK`.
    Completing,
    /// Every file verified and the session acknowledged.
    Done,
    /// The session failed and cannot continue.
    Failed,
    /// The session was cancelled by either side.
    Cancelled,
}

impl SenderState {
    /// Every sender state, for exhaustive checks.
    pub const ALL: [SenderState; 8] = [
        SenderState::Drafting,
        SenderState::Offering,
        SenderState::Active,
        SenderState::Paused,
        SenderState::Completing,
        SenderState::Done,
        SenderState::Failed,
        SenderState::Cancelled,
    ];

    /// Whether no further move is possible from this state.
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            SenderState::Done | SenderState::Failed | SenderState::Cancelled
        )
    }

    /// The state's name, for logs and errors.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            SenderState::Drafting => "drafting",
            SenderState::Offering => "offering",
            SenderState::Active => "active",
            SenderState::Paused => "paused",
            SenderState::Completing => "completing",
            SenderState::Done => "done",
            SenderState::Failed => "failed",
            SenderState::Cancelled => "cancelled",
        }
    }
}

/// Events the sender's session reacts to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SenderEvent {
    /// The user confirmed the offer and it was sent.
    OfferSent,
    /// `OFFER_ACK` arrived with at least one accepted file.
    OfferAccepted,
    /// `REJECT` arrived, or `OFFER_ACK` accepted nothing.
    OfferRejected,
    /// A data frame was sent.
    ChunksSent,
    /// `PROGRESS_ACK` arrived.
    ProgressAcked,
    /// The transfer was paused, by either side or by the network.
    PauseRequested,
    /// The receiver's resume information was accepted and streaming continues.
    ResumeAccepted,
    /// Every byte of every accepted file has been sent.
    FilesStreamed,
    /// Every file verified at the receiver.
    AllVerified,
    /// A file failed verification at the receiver.
    VerificationFailed,
    /// The session failed for any other reason.
    Fail,
    /// Either side cancelled.
    Cancel,
}

impl SenderEvent {
    /// Every sender event, for exhaustive checks.
    pub const ALL: [SenderEvent; 12] = [
        SenderEvent::OfferSent,
        SenderEvent::OfferAccepted,
        SenderEvent::OfferRejected,
        SenderEvent::ChunksSent,
        SenderEvent::ProgressAcked,
        SenderEvent::PauseRequested,
        SenderEvent::ResumeAccepted,
        SenderEvent::FilesStreamed,
        SenderEvent::AllVerified,
        SenderEvent::VerificationFailed,
        SenderEvent::Fail,
        SenderEvent::Cancel,
    ];

    /// The event's name, for logs and errors.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            SenderEvent::OfferSent => "offer-sent",
            SenderEvent::OfferAccepted => "offer-accepted",
            SenderEvent::OfferRejected => "offer-rejected",
            SenderEvent::ChunksSent => "chunks-sent",
            SenderEvent::ProgressAcked => "progress-acked",
            SenderEvent::PauseRequested => "pause-requested",
            SenderEvent::ResumeAccepted => "resume-accepted",
            SenderEvent::FilesStreamed => "files-streamed",
            SenderEvent::AllVerified => "all-verified",
            SenderEvent::VerificationFailed => "verification-failed",
            SenderEvent::Fail => "fail",
            SenderEvent::Cancel => "cancel",
        }
    }
}

/// Receiver-side states, from `connection-lifecycle.md` plus `Accepted` and
/// `Cancelled` (see the module documentation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReceiverState {
    /// Nothing offered.
    Idle,
    /// `OFFER` received, waiting for the local user to approve or decline.
    OfferPending,
    /// `OFFER_ACK` sent, waiting for `BEGIN`. No data may be accepted yet.
    Accepted,
    /// Data is arriving.
    Receiving,
    /// Streaming stopped, partial state kept.
    Paused,
    /// All bytes are in, whole-file hashes are being checked.
    Verifying,
    /// Every file verified.
    Done,
    /// The session failed.
    Failed,
    /// The session was cancelled.
    Cancelled,
}

impl ReceiverState {
    /// Every receiver state, for exhaustive checks.
    pub const ALL: [ReceiverState; 9] = [
        ReceiverState::Idle,
        ReceiverState::OfferPending,
        ReceiverState::Accepted,
        ReceiverState::Receiving,
        ReceiverState::Paused,
        ReceiverState::Verifying,
        ReceiverState::Done,
        ReceiverState::Failed,
        ReceiverState::Cancelled,
    ];

    /// Whether no further move is possible from this state.
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            ReceiverState::Done | ReceiverState::Failed | ReceiverState::Cancelled
        )
    }

    /// The state's name, for logs and errors.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            ReceiverState::Idle => "idle",
            ReceiverState::OfferPending => "offer-pending",
            ReceiverState::Accepted => "accepted",
            ReceiverState::Receiving => "receiving",
            ReceiverState::Paused => "paused",
            ReceiverState::Verifying => "verifying",
            ReceiverState::Done => "done",
            ReceiverState::Failed => "failed",
            ReceiverState::Cancelled => "cancelled",
        }
    }
}

/// Events the receiver's session reacts to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReceiverEvent {
    /// `OFFER` arrived.
    OfferReceived,
    /// The user approved, and `OFFER_ACK` was sent with at least one file.
    OfferApproved,
    /// The user declined, or `OFFER_ACK` was sent with an empty list.
    OfferDeclined,
    /// `BEGIN` arrived.
    BeginReceived,
    /// A verified chunk was written.
    ChunkAccepted,
    /// The transfer was paused.
    PauseRequested,
    /// The sender resumed and data is flowing again.
    ResumeStarted,
    /// Every byte of every accepted file has arrived.
    AllChunksReceived,
    /// Every whole-file hash matched.
    AllVerified,
    /// A whole-file hash did not match.
    VerificationFailed,
    /// The session failed for any other reason.
    Fail,
    /// Either side cancelled.
    Cancel,
}

impl ReceiverEvent {
    /// Every receiver event, for exhaustive checks.
    pub const ALL: [ReceiverEvent; 12] = [
        ReceiverEvent::OfferReceived,
        ReceiverEvent::OfferApproved,
        ReceiverEvent::OfferDeclined,
        ReceiverEvent::BeginReceived,
        ReceiverEvent::ChunkAccepted,
        ReceiverEvent::PauseRequested,
        ReceiverEvent::ResumeStarted,
        ReceiverEvent::AllChunksReceived,
        ReceiverEvent::AllVerified,
        ReceiverEvent::VerificationFailed,
        ReceiverEvent::Fail,
        ReceiverEvent::Cancel,
    ];

    /// The event's name, for logs and errors.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            ReceiverEvent::OfferReceived => "offer-received",
            ReceiverEvent::OfferApproved => "offer-approved",
            ReceiverEvent::OfferDeclined => "offer-declined",
            ReceiverEvent::BeginReceived => "begin-received",
            ReceiverEvent::ChunkAccepted => "chunk-accepted",
            ReceiverEvent::PauseRequested => "pause-requested",
            ReceiverEvent::ResumeStarted => "resume-started",
            ReceiverEvent::AllChunksReceived => "all-chunks-received",
            ReceiverEvent::AllVerified => "all-verified",
            ReceiverEvent::VerificationFailed => "verification-failed",
            ReceiverEvent::Fail => "fail",
            ReceiverEvent::Cancel => "cancel",
        }
    }
}

fn transition_sender(from: SenderState, event: SenderEvent) -> Option<SenderState> {
    use SenderEvent as E;
    use SenderState as S;
    match (from, event) {
        (S::Drafting, E::OfferSent) => Some(S::Offering),
        (S::Offering, E::OfferAccepted) => Some(S::Active),
        (S::Offering, E::OfferRejected) => Some(S::Cancelled),
        (S::Active, E::ChunksSent | E::ProgressAcked) => Some(S::Active),
        (S::Active, E::PauseRequested) => Some(S::Paused),
        (S::Active, E::FilesStreamed) => Some(S::Completing),
        (S::Paused, E::ResumeAccepted) => Some(S::Active),
        (S::Completing, E::AllVerified) => Some(S::Done),
        (S::Completing, E::VerificationFailed) => Some(S::Failed),
        _ => match event {
            E::Cancel if !from.is_terminal() => Some(S::Cancelled),
            E::Fail if !from.is_terminal() => Some(S::Failed),
            _ => None,
        },
    }
}

fn transition_receiver(from: ReceiverState, event: ReceiverEvent) -> Option<ReceiverState> {
    use ReceiverEvent as E;
    use ReceiverState as S;
    match (from, event) {
        (S::Idle, E::OfferReceived) => Some(S::OfferPending),
        (S::OfferPending, E::OfferApproved) => Some(S::Accepted),
        (S::OfferPending, E::OfferDeclined) => Some(S::Cancelled),
        (S::Accepted, E::BeginReceived) => Some(S::Receiving),
        (S::Receiving, E::ChunkAccepted) => Some(S::Receiving),
        (S::Receiving, E::PauseRequested) => Some(S::Paused),
        (S::Receiving, E::AllChunksReceived) => Some(S::Verifying),
        (S::Paused, E::ResumeStarted) => Some(S::Receiving),
        (S::Verifying, E::AllVerified) => Some(S::Done),
        (S::Verifying, E::VerificationFailed) => Some(S::Failed),
        _ => match event {
            E::Cancel if !from.is_terminal() => Some(S::Cancelled),
            E::Fail if !from.is_terminal() => Some(S::Failed),
            _ => None,
        },
    }
}

/// The sender's view of one transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SenderSession {
    state: SenderState,
    manifest_hash: Digest,
}

impl SenderSession {
    /// Starts a session in [`SenderState::Drafting`] for a manifest.
    #[must_use]
    pub fn new(manifest_hash: Digest) -> Self {
        SenderSession {
            state: SenderState::Drafting,
            manifest_hash,
        }
    }

    /// The current state.
    #[must_use]
    pub const fn state(&self) -> SenderState {
        self.state
    }

    /// The manifest hash that identifies this session.
    #[must_use]
    pub const fn manifest_hash(&self) -> Digest {
        self.manifest_hash
    }

    /// Applies an event, returning the new state or rejecting the move.
    pub fn apply(&mut self, event: SenderEvent) -> Result<SenderState> {
        match transition_sender(self.state, event) {
            Some(next) => {
                self.state = next;
                Ok(next)
            }
            None => Err(Error::IllegalTransition {
                from: self.state.as_str(),
                event: event.as_str(),
            }),
        }
    }

    /// Resumes a paused session against a manifest hash.
    ///
    /// A resume is only valid for the manifest the session started with; a
    /// different manifest is a different session and needs a fresh offer
    /// (error 3005).
    pub fn resume(&mut self, manifest_hash: Digest) -> Result<SenderState> {
        if manifest_hash != self.manifest_hash {
            return Err(Error::ManifestMismatch {
                expected: self.manifest_hash.to_hex(),
                actual: manifest_hash.to_hex(),
            });
        }
        self.apply(SenderEvent::ResumeAccepted)
    }
}

/// The receiver's view of one transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiverSession {
    state: ReceiverState,
    manifest_hash: Digest,
}

impl ReceiverSession {
    /// Starts a session in [`ReceiverState::Idle`].
    #[must_use]
    pub fn new(manifest_hash: Digest) -> Self {
        ReceiverSession {
            state: ReceiverState::Idle,
            manifest_hash,
        }
    }

    /// The current state.
    #[must_use]
    pub const fn state(&self) -> ReceiverState {
        self.state
    }

    /// The manifest hash this session holds partial state for.
    #[must_use]
    pub const fn manifest_hash(&self) -> Digest {
        self.manifest_hash
    }

    /// Applies an event, returning the new state or rejecting the move.
    pub fn apply(&mut self, event: ReceiverEvent) -> Result<ReceiverState> {
        match transition_receiver(self.state, event) {
            Some(next) => {
                self.state = next;
                Ok(next)
            }
            None => Err(Error::IllegalTransition {
                from: self.state.as_str(),
                event: event.as_str(),
            }),
        }
    }

    /// Resumes a paused session against a manifest hash.
    pub fn resume(&mut self, manifest_hash: Digest) -> Result<ReceiverState> {
        if manifest_hash != self.manifest_hash {
            return Err(Error::ManifestMismatch {
                expected: self.manifest_hash.to_hex(),
                actual: manifest_hash.to_hex(),
            });
        }
        self.apply(ReceiverEvent::ResumeStarted)
    }

    /// Whether the receiver may accept a data frame right now.
    ///
    /// Data is refused until the offer has been approved and `BEGIN` has
    /// arrived, which is the invariant `protocol-specification.md` §6.1 and the
    /// acceptance criterion AC-T7 both require.
    #[must_use]
    pub const fn accepts_data(&self) -> bool {
        matches!(self.state, ReceiverState::Receiving)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash(seed: u8) -> Digest {
        Digest::from_bytes([seed; 32])
    }

    /// The transition table, written out independently of the implementation.
    /// `None` means the move must be rejected.
    fn sender_expectations() -> Vec<(SenderState, SenderEvent, Option<SenderState>)> {
        use SenderEvent as E;
        use SenderState as S;
        let mut rows = Vec::new();
        for state in S::ALL {
            for event in E::ALL {
                let expected = match (state, event) {
                    (S::Drafting, E::OfferSent) => Some(S::Offering),
                    (S::Offering, E::OfferAccepted) => Some(S::Active),
                    (S::Offering, E::OfferRejected) => Some(S::Cancelled),
                    (S::Active, E::ChunksSent) => Some(S::Active),
                    (S::Active, E::ProgressAcked) => Some(S::Active),
                    (S::Active, E::PauseRequested) => Some(S::Paused),
                    (S::Active, E::FilesStreamed) => Some(S::Completing),
                    (S::Paused, E::ResumeAccepted) => Some(S::Active),
                    (S::Completing, E::AllVerified) => Some(S::Done),
                    (S::Completing, E::VerificationFailed) => Some(S::Failed),
                    (S::Done, E::Cancel | E::Fail) => None,
                    (S::Failed, E::Cancel | E::Fail) => None,
                    (S::Cancelled, E::Cancel | E::Fail) => None,
                    (_, E::Cancel) => Some(S::Cancelled),
                    (_, E::Fail) => Some(S::Failed),
                    _ => None,
                };
                rows.push((state, event, expected));
            }
        }
        rows
    }

    #[test]
    fn every_sender_pair_matches_the_table() {
        for (state, event, expected) in sender_expectations() {
            let mut session = SenderSession {
                state,
                manifest_hash: hash(1),
            };
            let actual = session.apply(event);
            match expected {
                Some(next) => {
                    assert_eq!(
                        actual.expect("legal move"),
                        next,
                        "{} + {} should reach {}",
                        state.as_str(),
                        event.as_str(),
                        next.as_str()
                    );
                    assert_eq!(session.state(), next);
                }
                None => {
                    assert!(
                        actual.is_err(),
                        "{} + {} must be rejected",
                        state.as_str(),
                        event.as_str()
                    );
                    assert_eq!(session.state(), state, "a rejected move must not move");
                }
            }
        }
    }

    /// The receiver's table, written out independently of the implementation.
    fn receiver_expectations() -> Vec<(ReceiverState, ReceiverEvent, Option<ReceiverState>)> {
        use ReceiverEvent as E;
        use ReceiverState as S;
        let mut rows = Vec::new();
        for state in S::ALL {
            for event in E::ALL {
                let expected = match (state, event) {
                    (S::Idle, E::OfferReceived) => Some(S::OfferPending),
                    (S::OfferPending, E::OfferApproved) => Some(S::Accepted),
                    (S::OfferPending, E::OfferDeclined) => Some(S::Cancelled),
                    (S::Accepted, E::BeginReceived) => Some(S::Receiving),
                    (S::Receiving, E::ChunkAccepted) => Some(S::Receiving),
                    (S::Receiving, E::PauseRequested) => Some(S::Paused),
                    (S::Receiving, E::AllChunksReceived) => Some(S::Verifying),
                    (S::Paused, E::ResumeStarted) => Some(S::Receiving),
                    (S::Verifying, E::AllVerified) => Some(S::Done),
                    (S::Verifying, E::VerificationFailed) => Some(S::Failed),
                    (S::Done, E::Cancel | E::Fail) => None,
                    (S::Failed, E::Cancel | E::Fail) => None,
                    (S::Cancelled, E::Cancel | E::Fail) => None,
                    (_, E::Cancel) => Some(S::Cancelled),
                    (_, E::Fail) => Some(S::Failed),
                    _ => None,
                };
                rows.push((state, event, expected));
            }
        }
        rows
    }

    #[test]
    fn every_receiver_pair_matches_the_table() {
        for (state, event, expected) in receiver_expectations() {
            let mut session = ReceiverSession {
                state,
                manifest_hash: hash(2),
            };
            let actual = session.apply(event);
            match expected {
                Some(next) => {
                    assert_eq!(
                        actual.expect("legal move"),
                        next,
                        "{} + {} should reach {}",
                        state.as_str(),
                        event.as_str(),
                        next.as_str()
                    );
                }
                None => {
                    assert!(
                        actual.is_err(),
                        "{} + {} must be rejected",
                        state.as_str(),
                        event.as_str()
                    );
                    assert_eq!(session.state(), state);
                }
            }
        }
    }

    #[test]
    fn a_happy_path_sender_session_reaches_done() {
        let mut session = SenderSession::new(hash(1));
        assert_eq!(session.state(), SenderState::Drafting);
        session.apply(SenderEvent::OfferSent).expect("offer");
        session.apply(SenderEvent::OfferAccepted).expect("accepted");
        for _ in 0..10 {
            session.apply(SenderEvent::ChunksSent).expect("chunks");
        }
        session.apply(SenderEvent::FilesStreamed).expect("streamed");
        session.apply(SenderEvent::AllVerified).expect("verified");
        assert_eq!(session.state(), SenderState::Done);
    }

    #[test]
    fn a_happy_path_receiver_session_reaches_done() {
        let mut session = ReceiverSession::new(hash(2));
        session.apply(ReceiverEvent::OfferReceived).expect("offer");
        session
            .apply(ReceiverEvent::OfferApproved)
            .expect("approved");
        session.apply(ReceiverEvent::BeginReceived).expect("begin");
        session.apply(ReceiverEvent::ChunkAccepted).expect("chunk");
        session
            .apply(ReceiverEvent::AllChunksReceived)
            .expect("all in");
        session.apply(ReceiverEvent::AllVerified).expect("verified");
        assert_eq!(session.state(), ReceiverState::Done);
    }

    #[test]
    fn data_before_the_offer_is_acknowledged_is_refused() {
        // Sender side: no stream before OFFER_ACK.
        let mut sender = SenderSession::new(hash(1));
        let err = sender.apply(SenderEvent::ChunksSent).expect_err("refused");
        assert_eq!(err.protocol_code(), 1004);
        // Receiver side: no data while the offer waits for the user.
        let mut receiver = ReceiverSession::new(hash(2));
        receiver.apply(ReceiverEvent::OfferReceived).expect("offer");
        assert!(!receiver.accepts_data());
        assert!(receiver.apply(ReceiverEvent::ChunkAccepted).is_err());
        // Not even after approval, before BEGIN.
        receiver
            .apply(ReceiverEvent::OfferApproved)
            .expect("approved");
        assert!(!receiver.accepts_data());
        assert!(receiver.apply(ReceiverEvent::ChunkAccepted).is_err());
        receiver.apply(ReceiverEvent::BeginReceived).expect("begin");
        assert!(receiver.accepts_data());
        receiver
            .apply(ReceiverEvent::ChunkAccepted)
            .expect("now allowed");
    }

    #[test]
    fn a_rejected_offer_ends_the_session_without_streaming() {
        let mut session = SenderSession::new(hash(1));
        session.apply(SenderEvent::OfferSent).expect("offer");
        session.apply(SenderEvent::OfferRejected).expect("declined");
        assert_eq!(session.state(), SenderState::Cancelled);
        assert!(session.apply(SenderEvent::OfferAccepted).is_err());
    }

    #[test]
    fn a_failed_verification_fails_the_session() {
        let mut session = SenderSession::new(hash(1));
        session.apply(SenderEvent::OfferSent).expect("offer");
        session.apply(SenderEvent::OfferAccepted).expect("accepted");
        session.apply(SenderEvent::FilesStreamed).expect("streamed");
        session
            .apply(SenderEvent::VerificationFailed)
            .expect("failed");
        assert_eq!(session.state(), SenderState::Failed);
        assert!(session.apply(SenderEvent::AllVerified).is_err());
    }

    #[test]
    fn terminal_states_absorb_everything_but_cancel_and_fail_work_from_every_live_state() {
        for state in SenderState::ALL {
            for event in SenderEvent::ALL {
                let mut session = SenderSession {
                    state,
                    manifest_hash: hash(1),
                };
                let result = session.apply(event);
                if state.is_terminal() {
                    assert!(
                        result.is_err(),
                        "{} must reject {}",
                        state.as_str(),
                        event.as_str()
                    );
                }
                if event == SenderEvent::Cancel && !state.is_terminal() {
                    assert_eq!(session.state(), SenderState::Cancelled);
                }
                if event == SenderEvent::Fail && !state.is_terminal() {
                    assert_eq!(session.state(), SenderState::Failed);
                }
            }
        }
        for state in ReceiverState::ALL {
            for event in ReceiverEvent::ALL {
                let mut session = ReceiverSession {
                    state,
                    manifest_hash: hash(2),
                };
                let result = session.apply(event);
                if state.is_terminal() {
                    assert!(
                        result.is_err(),
                        "{} must reject {}",
                        state.as_str(),
                        event.as_str()
                    );
                }
                if event == ReceiverEvent::Cancel && !state.is_terminal() {
                    assert_eq!(session.state(), ReceiverState::Cancelled);
                }
            }
        }
    }

    #[test]
    fn pausing_and_resuming_returns_to_active() {
        let mut session = SenderSession::new(hash(1));
        session.apply(SenderEvent::OfferSent).expect("offer");
        session.apply(SenderEvent::OfferAccepted).expect("accepted");
        session.apply(SenderEvent::PauseRequested).expect("paused");
        assert_eq!(session.state(), SenderState::Paused);
        // Resuming while not paused is refused.
        let mut active = SenderSession::new(hash(1));
        active.apply(SenderEvent::OfferSent).expect("offer");
        active.apply(SenderEvent::OfferAccepted).expect("accepted");
        assert!(active.apply(SenderEvent::ResumeAccepted).is_err());
        session.resume(hash(1)).expect("resumed");
        assert_eq!(session.state(), SenderState::Active);
    }

    #[test]
    fn resuming_a_different_manifest_is_refused() {
        let mut session = SenderSession::new(hash(1));
        session.apply(SenderEvent::OfferSent).expect("offer");
        session.apply(SenderEvent::OfferAccepted).expect("accepted");
        session.apply(SenderEvent::PauseRequested).expect("paused");
        let err = session.resume(hash(9)).expect_err("different manifest");
        assert_eq!(err.protocol_code(), 3005);
        assert_eq!(session.state(), SenderState::Paused);
        assert_eq!(session.manifest_hash(), hash(1));
    }
}
