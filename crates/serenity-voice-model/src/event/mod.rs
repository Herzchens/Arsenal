mod from;
#[cfg(test)]
mod tests;

use serde::de::value::U8Deserializer;
use serde::de::{Deserializer, Error as DeError, IntoDeserializer, Unexpected};
use serde::ser::{SerializeStruct, Serializer};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::opcode::Opcode;
use crate::payload::*;

/// A representation of data received for voice gateway events.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Event {
    /// Used to begin a voice websocket connection.
    Identify(Identify),
    /// Used to select the voice protocol and encryption mechanism.
    SelectProtocol(SelectProtocol),
    /// Server's response to the client's Identify operation. Contains session-specific
    /// information, e.g. SSRC, and supported encryption modes.
    Ready(Ready),
    /// Periodic messages used to keep the websocket connection alive.
    Heartbeat(Heartbeat),
    /// Server's confirmation of a negotiated encryption scheme.
    SessionDescription(SessionDescription),
    /// A voice event denoting that someone is speaking.
    Speaking(Speaking),
    /// Acknowledgement from the server for a prior voice heartbeat.
    HeartbeatAck(HeartbeatAck),
    /// Sent by the client after a disconnect to attempt to resume a session.
    Resume(Resume),
    /// Used to determine how often the client must send a heartbeat.
    Hello(Hello),
    /// Message received if a Resume request was successful.
    Resumed,
    /// Status update in the current channel, indicating that a user has connected.
    ClientConnect(ClientConnect),
    /// Status update in the current channel, indicating that a user has disconnected.
    ClientDisconnect(ClientDisconnect),
    /// Video stream information (unused by bots).
    Video(Video),
    /// List of user IDs currently in the voice channel.
    ClientsConnect(ClientsConnect),
    /// Media sink wants update (unused by bots).
    MediaSinkWants(MediaSinkWants),
    /// Voice backend version (unused by bots).
    VoiceBackendVersion(VoiceBackendVersion),
    /// Channel options update (unused by bots).
    ChannelOptionsUpdate(ChannelOptionsUpdate),
    /// User flags update (muted, deafened, etc.).
    Flags(Flags),
    /// Platform information for a user.
    Platform(Platform),
    /// DAVE: Signals the bot is ready for group operations after epoch transition.
    DaveTransitionReady(DaveTransitionReady),
    /// DAVE: Notifies of an upcoming epoch change.
    DavePrepareEpoch(DavePrepareEpoch),
    /// DAVE: Provides the external sender package for MLS group initialization.
    DaveMlsExternalSender(DaveMlsExternalSender),
    /// DAVE: Sends the key package for MLS group participation.
    DaveMlsKeyPackage(DaveMlsKeyPackage),
    /// DAVE: Provides proposals for group member changes.
    DaveMlsProposals(DaveMlsProposals),
    /// DAVE: Provides a commit with optional welcome for group transitions.
    DaveMlsCommitWelcome(DaveMlsCommitWelcome),
    /// DAVE: Provides the welcome message for new members.
    DaveMlsWelcome(DaveMlsWelcome),
    /// DAVE: Prepares for a protocol transition.
    DavePrepareTransition(DavePrepareTransition),
    /// DAVE: Executes a prepared protocol transition.
    DaveExecuteTransition(DaveExecuteTransition),
    /// DAVE: Announces a commit for group transition.
    DaveMlsAnnounceCommitTransition(DaveMlsAnnounceCommitTransition),
    /// DAVE: Reports an invalid commit or welcome message.
    DaveMlsInvalidCommitWelcome(DaveMlsInvalidCommitWelcome),
}

impl Event {
    pub fn kind(&self) -> Opcode {
        use Event::*;
        match self {
            Identify(_) => Opcode::Identify,
            SelectProtocol(_) => Opcode::SelectProtocol,
            Ready(_) => Opcode::Ready,
            Heartbeat(_) => Opcode::Heartbeat,
            SessionDescription(_) => Opcode::SessionDescription,
            Speaking(_) => Opcode::Speaking,
            HeartbeatAck(_) => Opcode::HeartbeatAck,
            Resume(_) => Opcode::Resume,
            Hello(_) => Opcode::Hello,
            Resumed => Opcode::Resumed,
            Video(_) => Opcode::Video,
            ClientsConnect(_) => Opcode::ClientsConnect,
            ClientConnect(_) => Opcode::ClientConnect,
            ClientDisconnect(_) => Opcode::ClientDisconnect,
            MediaSinkWants(_) => Opcode::MediaSinkWants,
            VoiceBackendVersion(_) => Opcode::VoiceBackendVersion,
            ChannelOptionsUpdate(_) => Opcode::ChannelOptionsUpdate,
            Flags(_) => Opcode::Flags,
            Platform(_) => Opcode::Platform,
            DaveTransitionReady(_) => Opcode::DaveTransitionReady,
            DavePrepareEpoch(_) => Opcode::DavePrepareEpoch,
            DaveMlsExternalSender(_) => Opcode::DaveMlsExternalSender,
            DaveMlsKeyPackage(_) => Opcode::DaveMlsKeyPackage,
            DaveMlsProposals(_) => Opcode::DaveMlsProposals,
            DaveMlsCommitWelcome(_) => Opcode::DaveMlsCommitWelcome,
            DaveMlsWelcome(_) => Opcode::DaveMlsWelcome,
            DavePrepareTransition(_) => Opcode::DavePrepareTransition,
            DaveExecuteTransition(_) => Opcode::DaveExecuteTransition,
            DaveMlsAnnounceCommitTransition(_) => Opcode::DaveMlsAnnounceCommitTransition,
            DaveMlsInvalidCommitWelcome(_) => Opcode::DaveMlsInvalidCommitWelcome,
        }
    }
}

impl Serialize for Event {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut s = serializer.serialize_struct("Event", 2)?;

        s.serialize_field("op", &self.kind())?;

        use Event::*;
        match self {
            Identify(e) => s.serialize_field("d", e)?,
            SelectProtocol(e) => s.serialize_field("d", e)?,
            Ready(e) => s.serialize_field("d", e)?,
            Heartbeat(e) => s.serialize_field("d", e)?,
            SessionDescription(e) => s.serialize_field("d", e)?,
            Speaking(e) => s.serialize_field("d", e)?,
            HeartbeatAck(e) => s.serialize_field("d", e)?,
            Resume(e) => s.serialize_field("d", e)?,
            Hello(e) => s.serialize_field("d", e)?,
            Resumed => s.serialize_field("d", &None::<()>)?,
            Video(e) => s.serialize_field("d", e)?,
            ClientsConnect(e) => s.serialize_field("d", e)?,
            ClientConnect(e) => s.serialize_field("d", e)?,
            ClientDisconnect(e) => s.serialize_field("d", e)?,
            MediaSinkWants(e) => s.serialize_field("d", e)?,
            VoiceBackendVersion(e) => s.serialize_field("d", e)?,
            ChannelOptionsUpdate(e) => s.serialize_field("d", e)?,
            Flags(e) => s.serialize_field("d", e)?,
            Platform(e) => s.serialize_field("d", e)?,
            DaveTransitionReady(e) => s.serialize_field("d", e)?,
            DavePrepareEpoch(e) => s.serialize_field("d", e)?,
            DaveMlsExternalSender(e) => s.serialize_field("d", e)?,
            DaveMlsKeyPackage(e) => s.serialize_field("d", e)?,
            DaveMlsProposals(e) => s.serialize_field("d", e)?,
            DaveMlsCommitWelcome(e) => s.serialize_field("d", e)?,
            DaveMlsWelcome(e) => s.serialize_field("d", e)?,
            DavePrepareTransition(e) => s.serialize_field("d", e)?,
            DaveExecuteTransition(e) => s.serialize_field("d", e)?,
            DaveMlsAnnounceCommitTransition(e) => s.serialize_field("d", e)?,
            DaveMlsInvalidCommitWelcome(e) => s.serialize_field("d", e)?,
        }

        s.end()
    }
}

/// A message as it is on the wire.
#[derive(Deserialize)]
struct Frame<'a> {
    op: u8,
    #[serde(borrow)]
    d: &'a RawValue,
    seq: Option<i64>,
}

impl Frame<'_> {
    fn event(&self) -> Result<Event, serde_json::Error> {
        let raw: U8Deserializer<serde_json::Error> = self.op.into_deserializer();
        let op = Opcode::deserialize(raw).map_err(|_| {
            DeError::invalid_value(
                Unexpected::Unsigned(self.op.into()),
                &"opcode in [0--20] + [21--31]",
            )
        })?;
        let d = self.d.get();

        match op {
        Opcode::Identify => serde_json::from_str::<Identify>(d).map(Into::into),
        Opcode::SelectProtocol => serde_json::from_str::<SelectProtocol>(d).map(Into::into),
        Opcode::Ready => serde_json::from_str::<Ready>(d).map(Into::into),
        Opcode::Heartbeat => serde_json::from_str::<Heartbeat>(d).map(Into::into),
        Opcode::HeartbeatAck => serde_json::from_str::<HeartbeatAck>(d).map(Into::into),
        Opcode::SessionDescription =>
            serde_json::from_str::<SessionDescription>(d).map(Into::into),
        Opcode::Speaking => serde_json::from_str::<Speaking>(d).map(Into::into),
        Opcode::Resume => serde_json::from_str::<Resume>(d).map(Into::into),
        Opcode::Hello => serde_json::from_str::<Hello>(d).map(Into::into),
        Opcode::Resumed => Ok(Event::Resumed),
        Opcode::Video => serde_json::from_str::<Video>(d).map(Into::into),
        Opcode::ClientsConnect => serde_json::from_str::<ClientsConnect>(d).map(Into::into),
        Opcode::ClientConnect => serde_json::from_str::<ClientConnect>(d).map(Into::into),
        Opcode::ClientDisconnect => serde_json::from_str::<ClientDisconnect>(d).map(Into::into),
        Opcode::MediaSinkWants => serde_json::from_str::<MediaSinkWants>(d).map(Into::into),
        Opcode::VoiceBackendVersion =>
            serde_json::from_str::<VoiceBackendVersion>(d).map(Into::into),
        Opcode::ChannelOptionsUpdate =>
            serde_json::from_str::<ChannelOptionsUpdate>(d).map(Into::into),
        Opcode::Flags => serde_json::from_str::<Flags>(d).map(Into::into),
        Opcode::Platform => serde_json::from_str::<Platform>(d).map(Into::into),
        Opcode::DaveTransitionReady =>
            serde_json::from_str::<DaveTransitionReady>(d).map(Into::into),
        Opcode::DavePrepareEpoch => serde_json::from_str::<DavePrepareEpoch>(d).map(Into::into),
        Opcode::DaveMlsExternalSender =>
            serde_json::from_str::<DaveMlsExternalSender>(d).map(Into::into),
        Opcode::DaveMlsKeyPackage =>
            serde_json::from_str::<DaveMlsKeyPackage>(d).map(Into::into),
        Opcode::DaveMlsProposals => serde_json::from_str::<DaveMlsProposals>(d).map(Into::into),
        Opcode::DaveMlsCommitWelcome =>
            serde_json::from_str::<DaveMlsCommitWelcome>(d).map(Into::into),
        Opcode::DaveMlsWelcome => serde_json::from_str::<DaveMlsWelcome>(d).map(Into::into),
        Opcode::DavePrepareTransition =>
            serde_json::from_str::<DavePrepareTransition>(d).map(Into::into),
        Opcode::DaveExecuteTransition =>
            serde_json::from_str::<DaveExecuteTransition>(d).map(Into::into),
        Opcode::DaveMlsAnnounceCommitTransition =>
            serde_json::from_str::<DaveMlsAnnounceCommitTransition>(d).map(Into::into),
        Opcode::DaveMlsInvalidCommitWelcome =>
            serde_json::from_str::<DaveMlsInvalidCommitWelcome>(d).map(Into::into),
        }
    }
}

/// A message from the server and the number it has, if it has one.
///
/// The number counts even if the message is not understood: the client reports
/// the last one it received, and the server drops what came before.
#[derive(Debug)]
pub struct Numbered<E> {
    pub seq: Option<i64>,
    pub event: Result<Event, E>,
}

impl Numbered<serde_json::Error> {
    /// Reads a text message. Fails if it is no message of the gateway at all.
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        let frame: Frame<'_> = serde_json::from_str(text)?;
        Ok(Self {
            seq: frame.seq,
            event: frame.event(),
        })
    }
}

impl<'de> Deserialize<'de> for Event {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Frame::deserialize(deserializer)?.event().map_err(DeError::custom)
    }
}
