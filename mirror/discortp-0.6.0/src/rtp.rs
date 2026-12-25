//! Readers and writers for the [Real-time Transport Protocol].
//!
//! *These are included when using the `"rtp"` feature.*
//!
//! [Real-time Transport Protocol]: https://tools.ietf.org/html/rfc3550

use crate::{
	view::{length, packet},
	wrap::{Wrap16, Wrap32},
};

packet! {
	/// Packet header for the [Real-time Transport Protocol].
	///
	/// A description of fields:
	///
	/// ## `version`
	/// RTP version. Should be `2`.
	///
	/// ## `padding`
	/// Packet contains padding octets which are not part of the payload.
	/// The last byte of the payload contains the
	/// count of bytes to be ignored from the end (including itself).
	///
	/// ## `extension`
	/// If set, the fixed header must be followed by exactly one [`RtpExtensionPacket`].
	///
	/// ## `csrc_count`
	/// Number of CSRC identifiers following the fixed header.
	///
	/// ## `marker`
	/// Bitflag with application/profile-specific meaning, *e.g.*, frame boundaries.
	///
	/// ## `payload_type`
	/// Describes the format of the RTP [`payload`].
	///
	/// ## `sequence`
	/// Increments by `1` for every packet sent, and used to detect packet loss
	/// or enable reordering.
	///
	/// Should be initialised to a random number.
	///
	/// ## `timestamp`
	/// Sampling instant for the first octet of the payload: must be derived from a
	/// monotonically and linearly increasing clock. If data are generated periodically,
	/// then the measure should be derived from the sample clock (*e.g.*, increment by
	/// one for every sampling period).
	///
	/// Should be initialised to a random number.
	///
	/// ## `ssrc`
	/// Synchronisation Source, identifying the sender.
	///
	/// Should be initialised to a random number.
	///
	/// ## `csrc_list`
	/// Used to identify contributing SSRCs in the packet (*i.e.*, to allow speaker
	/// detection if packets are mixed and re-encoded along the path).
	///
	/// ## `payload`
	/// Bytes of the RTP body.
	///
	/// [`payload`]: #method.payload
	/// [`RtpExtensionPacket`]: struct.RtpExtensionPacket.html
	/// [Real-time Transport Protocol]: https://tools.ietf.org/html/rfc3550
	RtpPacket, MutableRtpPacket, 12;
	payload: |p: &[u8]| 12 + 4 * usize::from(p[0] & 0b1111), usize::MAX;
	bits get_version set_version: 0 >> 6 & 0b11, u8, |n| n, |n| n;
	bits get_padding set_padding: 0 >> 5 & 0b1, u8, |n| n, |n| n;
	bits get_extension set_extension: 0 >> 4 & 0b1, u8, |n| n, |n| n;
	bits get_csrc_count set_csrc_count: 0 >> 0 & 0b1111, u8, |n| n, |n| n;
	bits get_marker set_marker: 1 >> 7 & 0b1, u8, |n| n, |n| n;
	bits get_payload_type set_payload_type: 1 >> 0 & 0b111_1111, RtpType, RtpType::new, |t: RtpType| t.code();
	be u16, get_sequence set_sequence: |_: &[u8]| 2, Wrap16, Wrap16::new, u16::from;
	be u32, get_timestamp set_timestamp: |_: &[u8]| 4, Wrap32, Wrap32::new, u32::from;
	be u32, get_ssrc set_ssrc: |_: &[u8]| 8, u32, |n| n, |n| n;
	bytes get_csrc_list_raw get_csrc_list_raw_mut: 12, |p: &[u8]| 4 * usize::from(p[0] & 0b1111);
}

packet! {
	/// Extension data for an [`RtpPacket`] packet.
	///
	/// A description of fields:
	///
	/// ## `info`
	/// Profile-defined, usually an extension type.
	///
	/// ## `length`
	/// Number of 32-bit words in `ext_data`. `0` is valid.
	///
	/// ## `ext_data`
	/// Application-defined extension data.
	///
	/// ## `payload`
	/// Remainder of packet data.
	///
	/// [`RtpPacket`]: struct.RtpPacket.html
	RtpExtensionPacket, MutableRtpExtensionPacket, 4;
	payload: |p: &[u8]| 4 + 4 * length(p, 2), usize::MAX;
	be u16, get_info set_info: |_: &[u8]| 0, u16, |n| n, |n| n;
	be u16, get_length set_length: |_: &[u8]| 2, u16, |n| n, |n| n;
	bytes get_ext_data_raw get_ext_data_raw_mut: 4, |p: &[u8]| 4 * length(p, 2);
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
/// RTP message types. These define the packet format used for the payload.
///
/// See the [IANA page] on the matter for an up-to-date-list.
///
/// [IANA page]: https://www.iana.org/assignments/rtp-parameters/rtp-parameters.xhtml#rtp-parameters-1
pub enum RtpType {
	/// Code 0.
	Pcmu,

	/// Code 3.
	Gsm,

	/// Code 4.
	G723,

	/// Code 5--6, 16--17.
	Dvi4(u8),

	/// Code 7.
	Lpc,

	/// Code 8.
	Pcma,

	/// Code 9.
	G722,

	/// Code 10.
	L16Stereo,

	/// Code 11.
	L16Mono,

	/// Code 12.
	Qcelp,

	/// Code 13.
	Cn,

	/// Code 14.
	Mpa,

	/// Code 15.
	G728,

	/// Code 18.
	G729,

	/// Code 25.
	CelB,

	/// Code 26.
	Jpeg,

	/// Code 28.
	Nv,

	/// Code 31.
	H261,

	/// Code 32.
	Mpv,

	/// Code 33.
	Mp2t,

	/// Code 34.
	H263,

	/// Dynamically assigned payload type (codes >= 96).
	Dynamic(u8),

	/// Reserved payload types, typically to mitigate RTCP packet type collisions (1--2, 19, 72--76).
	Reserved(u8),

	/// Unassigned payload type (all remaining < 128).
	Unassigned(u8),

	/// Code point too high for u7: application error?
	Illegal(u8),
}

impl RtpType {
	#[must_use]
	pub fn new(val: u8) -> Self {
		match val {
			0 => Self::Pcmu,
			3 => Self::Gsm,
			4 => Self::G723,
			5 | 6 | 16 | 17 => Self::Dvi4(val),
			7 => Self::Lpc,
			8 => Self::Pcma,
			9 => Self::G722,
			10 => Self::L16Stereo,
			11 => Self::L16Mono,
			12 => Self::Qcelp,
			13 => Self::Cn,
			14 => Self::Mpa,
			15 => Self::G728,
			18 => Self::G729,
			25 => Self::CelB,
			26 => Self::Jpeg,
			28 => Self::Nv,
			31 => Self::H261,
			32 => Self::Mpv,
			33 => Self::Mp2t,
			34 => Self::H263,
			1..=2 | 19 | 72..=76 => Self::Reserved(val),
			96..=127 => Self::Dynamic(val),
			128..=255 => Self::Illegal(val),
			_ => Self::Unassigned(val),
		}
	}

	/// The number on the wire.
	#[must_use]
	pub fn code(&self) -> u8 {
		match self {
			Self::Pcmu => 0,
			Self::Gsm => 3,
			Self::G723 => 4,
			Self::Lpc => 7,
			Self::Pcma => 8,
			Self::G722 => 9,
			Self::L16Stereo => 10,
			Self::L16Mono => 11,
			Self::Qcelp => 12,
			Self::Cn => 13,
			Self::Mpa => 14,
			Self::G728 => 15,
			Self::G729 => 18,
			Self::CelB => 25,
			Self::Jpeg => 26,
			Self::Nv => 28,
			Self::H261 => 31,
			Self::Mpv => 32,
			Self::Mp2t => 33,
			Self::H263 => 34,

			Self::Dvi4(val)
			| Self::Dynamic(val)
			| Self::Unassigned(val)
			| Self::Reserved(val)
			| Self::Illegal(val) => *val,
		}
	}
}
