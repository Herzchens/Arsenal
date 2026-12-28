//! Additional packet formats used by Discord.
//!
//! *These are included when using the `"discord"` feature.*

use crate::view::{length, packet};

packet! {
	/// Packet format for Discord's [IP Discovery], used in NAT tunnelling.
	///
	/// A description of fields:
	///
	/// ## [`pkt_type`]
	/// Denotes whether this packet is a request or response.
	///
	/// ## [`length`]
	/// Length (in bytes) of all successive fields.
	/// This controls the string length of [`address`].
	///
	/// In ordinary use, this should be set to 70.
	///
	/// ## [`ssrc`]
	/// SSRC that the requesting client has been assigned to use over RTP.
	///
	/// ## [`address`]
	/// Null-terminated C-string containing the address of the
	/// requester as seen by the server.
	///
	/// Requests should leave this empty.
	///
	/// ## [`port`]
	/// Client's source port, as seen by the server.
	///
	/// Requests may include their destination port.
	///
	/// ## [`payload`]
	/// No payload exists for this packet type: 0-length.
	///
	/// [IP Discovery]: https://discordapp.com/developers/docs/topics/voice-connections#ip-discovery
	/// [`pkt_type`]: #method.get_pkt_type
	/// [`length`]: #method.get_length
	/// [`ssrc`]: #method.get_ssrc
	/// [`address`]: #method.get_address_raw
	/// [`port`]: #method.get_port
	/// [`payload`]: #method.payload
	IpDiscoveryPacket, MutableIpDiscoveryPacket, 10;
	payload: |p: &[u8]| 10 + length(p, 2).saturating_sub(FIXED_SIZE_COMPONENT), 0;
	be u16, get_pkt_type set_pkt_type: |_: &[u8]| 0, IpDiscoveryType, IpDiscoveryType::new, |t: IpDiscoveryType| t.code();
	be u16, get_length set_length: |_: &[u8]| 2, u16, |n| n, |n| n;
	be u32, get_ssrc set_ssrc: |_: &[u8]| 4, u32, |n| n, |n| n;
	be u16, get_port set_port: |p: &[u8]| 8 + length(p, 2).saturating_sub(FIXED_SIZE_COMPONENT), u16, |n| n, |n| n;
	bytes get_address_raw get_address_raw_mut: 8, |p: &[u8]| length(p, 2).saturating_sub(FIXED_SIZE_COMPONENT);
}

packet! {
	/// Packet format for Discord's UDP Keepalives.
	///
	/// A description of fields:
	///
	/// ## [`ssrc`]
	/// SSRC of the sending source.
	///
	/// ## [`payload`]
	/// No payload exists for this packet type: 0-length.
	///
	/// [`ssrc`]: #method.get_ssrc
	/// [`payload`]: #method.payload
	KeepalivePacket, MutableKeepalivePacket, 4;
	payload: |_: &[u8]| 4, 0;
	be u32, get_ssrc set_ssrc: |_: &[u8]| 0, u32, |n| n, |n| n;
}

const FIXED_SIZE_COMPONENT: usize = core::mem::size_of::<u16>() + core::mem::size_of::<u32>();

const IP_DISCOVERY_LEN: usize = IpDiscoveryPacket::minimum_packet_size() + 64;

impl IpDiscoveryPacket<'_> {
	/// Standard packet length when using Discord-specified lengths.
	#[must_use]
	pub const fn const_packet_size() -> usize {
		IP_DISCOVERY_LEN
	}
}

impl MutableIpDiscoveryPacket<'_> {
	/// Standard packet length when using Discord-specified lengths.
	#[must_use]
	pub const fn const_packet_size() -> usize {
		IP_DISCOVERY_LEN
	}
}

/// Packet type for Discord's IP Discovery.
///
/// [`Other`] values are illegal.
///
/// [`Other`]: #variant.Other
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum IpDiscoveryType {
	Request,
	Response,
	Other(u16),
}

impl IpDiscoveryType {
	fn new(val: u16) -> Self {
		match val {
			1 => Self::Request,
			2 => Self::Response,
			_ => Self::Other(val),
		}
	}

	/// The number on the wire.
	#[must_use]
	pub fn code(&self) -> u16 {
		match self {
			Self::Request => 1,
			Self::Response => 2,
			Self::Other(n) => *n,
		}
	}
}
