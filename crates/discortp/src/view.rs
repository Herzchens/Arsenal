//! Views of a packet: its fields are read from and written to the bytes it borrows.

/// A packet in network byte order.
pub trait Packet {
	/// The whole buffer.
	fn packet(&self) -> &[u8];

	/// What follows the header.
	fn payload(&self) -> &[u8];
}

/// A packet that can be written to.
pub trait MutablePacket: Packet {
	/// The whole buffer.
	fn packet_mut(&mut self) -> &mut [u8];

	/// What follows the header.
	fn payload_mut(&mut self) -> &mut [u8];
}

/// The size of a packet whose buffer may be longer.
pub trait PacketSize: Packet {
	/// The header with all of its variable fields, but without the payload.
	fn packet_size(&self) -> usize;
}

/// A big-endian number in a packet. Bytes past the end of the packet read as zero, and
/// writing leaves them out.
pub(crate) trait Number: Sized {
	fn read(packet: &[u8], at: usize) -> Self;
	fn write(self, packet: &mut [u8], at: usize);
}

fn read<const N: usize>(packet: &[u8], at: usize) -> [u8; N] {
	core::array::from_fn(|i| packet.get(at + i).copied().unwrap_or(0))
}

fn write(bytes: &[u8], packet: &mut [u8], at: usize) {
	for (place, byte) in packet.iter_mut().skip(at).zip(bytes) {
		*place = *byte;
	}
}

macro_rules! numbers {
	($($type:ty)*) => {$(
		impl Number for $type {
			fn read(packet: &[u8], at: usize) -> Self {
				Self::from_be_bytes(read(packet, at))
			}

			fn write(self, packet: &mut [u8], at: usize) {
				write(&self.to_be_bytes(), packet, at);
			}
		}
	)*};
}
numbers!(u8 u16 u32);

/// The low 24 bits of a `u32`.
#[cfg(feature = "rtcp")]
pub(crate) struct U24(pub u32);

#[cfg(feature = "rtcp")]
impl Number for U24 {
	fn read(packet: &[u8], at: usize) -> Self {
		let [a, b, c] = read(packet, at);
		Self(u32::from_be_bytes([0, a, b, c]))
	}

	fn write(self, packet: &mut [u8], at: usize) {
		write(&self.0.to_be_bytes()[1..], packet, at);
	}
}

/// The length that a packet gives in the two bytes at `at`.
pub(crate) fn length(packet: &[u8], at: usize) -> usize {
	usize::from(u16::read(packet, at))
}

/// `len` bytes from `start` on, or as many as there are.
pub(crate) fn part(packet: &[u8], start: usize, len: usize) -> core::ops::Range<usize> {
	let start = start.min(packet.len());
	start..start.saturating_add(len).min(packet.len())
}

/// Declares the two views of a packet.
///
/// After the names comes the size of the smallest packet, then where the payload starts
/// and how long it is. Fields are given by
/// * `bits`: the byte they are in, how far to shift it, the mask afterwards, and the
///   type with its conversions;
/// * `be`: the number on the wire, the offset, and the type with its conversions;
/// * `bytes`: the offset and the length.
///
/// Offsets and lengths are closures over the bytes of the packet.
macro_rules! packet {
	(
		$(#[$doc:meta])*
		$view:ident, $view_mut:ident, $min:expr;
		payload: $start:expr, $len:expr;
		$(bits $bit_get:ident $bit_set:ident: $byte:literal >> $shift:literal & $mask:literal, $bit_type:ty, $bit_from:expr, $bit_into:expr;)*
		$(be $size:ty, $get:ident $set:ident: $at:expr, $type:ty, $from:expr, $into:expr;)*
		$(bytes $raw:ident $raw_mut:ident: $raw_at:expr, $raw_len:expr;)*
	) => {
		$(#[$doc])*
		#[derive(Eq, PartialEq)]
		pub struct $view<'p> {
			packet: &'p [u8],
		}

		$(#[$doc])*
		#[derive(Eq, PartialEq)]
		pub struct $view_mut<'p> {
			packet: &'p mut [u8],
		}

		impl<'p> $view<'p> {
			/// Views `packet`, unless it is too short for the fixed fields.
			#[must_use]
			pub fn new(packet: &'p [u8]) -> Option<Self> {
				(packet.len() >= $min).then_some(Self { packet })
			}
		}

		impl<'p> $view_mut<'p> {
			/// Views `packet`, unless it is too short for the fixed fields.
			pub fn new(packet: &'p mut [u8]) -> Option<Self> {
				(packet.len() >= $min).then_some(Self { packet })
			}

			/// The same packet, for reading only.
			#[must_use]
			pub fn to_immutable(&self) -> $view<'_> {
				$view { packet: self.packet }
			}

			$(
				pub fn $bit_set(&mut self, value: $bit_type) {
					let value: u8 = $bit_into(value);
					self.packet[$byte] = self.packet[$byte] & !($mask << $shift) | (value & $mask) << $shift;
				}
			)*

			$(
				pub fn $set(&mut self, value: $type) {
					let at = $at(&*self.packet);
					let value: $size = $into(value);
					$crate::view::Number::write(value, self.packet, at);
				}
			)*

			$(
				pub fn $raw_mut(&mut self) -> &mut [u8] {
					let range = $crate::view::part(self.packet, $raw_at, $raw_len(&*self.packet));
					&mut self.packet[range]
				}
			)*
		}

		impl $crate::view::MutablePacket for $view_mut<'_> {
			fn packet_mut(&mut self) -> &mut [u8] {
				self.packet
			}

			fn payload_mut(&mut self) -> &mut [u8] {
				let range = $crate::view::part(self.packet, $start(&*self.packet), $len);
				&mut self.packet[range]
			}
		}

		$crate::view::packet!(@read $view, $min, $start, $len,
			[$($bit_get, $byte, $shift, $mask, $bit_type, $bit_from;)*]
			[$($size, $get, $at, $type, $from;)*]
			[$($raw, $raw_at, $raw_len;)*]);
		$crate::view::packet!(@read $view_mut, $min, $start, $len,
			[$($bit_get, $byte, $shift, $mask, $bit_type, $bit_from;)*]
			[$($size, $get, $at, $type, $from;)*]
			[$($raw, $raw_at, $raw_len;)*]);
	};
	(@read $view:ident, $min:expr, $start:expr, $len:expr,
		[$($bit_get:ident, $byte:literal, $shift:literal, $mask:literal, $bit_type:ty, $bit_from:expr;)*]
		[$($size:ty, $get:ident, $at:expr, $type:ty, $from:expr;)*]
		[$($raw:ident, $raw_at:expr, $raw_len:expr;)*]
	) => {
		impl $view<'_> {
			/// The size of the fixed fields.
			#[must_use]
			pub const fn minimum_packet_size() -> usize {
				$min
			}

			$(
				#[must_use]
				pub fn $bit_get(&self) -> $bit_type {
					$bit_from(self.packet[$byte] >> $shift & $mask)
				}
			)*

			$(
				#[must_use]
				pub fn $get(&self) -> $type {
					$from(<$size as $crate::view::Number>::read(self.packet, $at(&*self.packet)))
				}
			)*

			$(
				#[must_use]
				pub fn $raw(&self) -> &[u8] {
					&self.packet[$crate::view::part(self.packet, $raw_at, $raw_len(&*self.packet))]
				}
			)*
		}

		impl $crate::view::Packet for $view<'_> {
			fn packet(&self) -> &[u8] {
				self.packet
			}

			fn payload(&self) -> &[u8] {
				&self.packet[$crate::view::part(self.packet, $start(&*self.packet), $len)]
			}
		}

		impl $crate::view::PacketSize for $view<'_> {
			fn packet_size(&self) -> usize {
				$start(&*self.packet)
			}
		}

		impl core::fmt::Debug for $view<'_> {
			fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
				f.debug_struct(stringify!($view))
					$(.field(stringify!($bit_get), &self.$bit_get()))*
					$(.field(stringify!($get), &self.$get()))*
					$(.field(stringify!($raw), &self.$raw()))*
					.finish()
			}
		}
	};
}
pub(crate) use packet;

#[cfg(all(test, feature = "discord", feature = "rtp"))]
mod tests {
	use super::*;
	use crate::{
		discord::{IpDiscoveryPacket, IpDiscoveryType, MutableIpDiscoveryPacket},
		rtp::{MutableRtpPacket, RtpPacket, RtpType},
	};

	#[test]
	fn fields_land_where_rfc_3550_puts_them() {
		let mut bytes = [0; 14];
		let mut rtp = MutableRtpPacket::new(&mut bytes).unwrap();
		rtp.set_version(2);
		rtp.set_marker(1);
		rtp.set_payload_type(RtpType::Dynamic(120));
		rtp.set_sequence(0x0102.into());
		rtp.set_timestamp(0x0304_0506.into());
		rtp.set_ssrc(0x0708_090a);
		rtp.payload_mut().fill(0xff);
		assert_eq!(bytes, [0x80, 0xf8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 0xff, 0xff]);
		assert!(RtpPacket::new(&bytes[..11]).is_none());
	}

	/// The published crate counted a contributing source as one byte.
	#[test]
	fn the_payload_starts_after_all_contributing_sources() {
		let mut bytes: [u8; 24] = core::array::from_fn(|i| u8::try_from(i).unwrap());
		bytes[0] = 0x82;
		let rtp = RtpPacket::new(&bytes).unwrap();
		assert_eq!(rtp.get_csrc_list_raw(), &bytes[12..20]);
		assert_eq!(rtp.payload(), &bytes[20..]);
		assert_eq!(rtp.packet_size(), 20);
	}

	/// The published crate panicked at each of these.
	#[test]
	fn a_malformed_discovery_reply_is_only_empty() {
		let mut bytes = [1; 74];
		for length in [0, 5, 71, u16::MAX] {
			MutableIpDiscoveryPacket::new(&mut bytes)
				.unwrap()
				.set_length(length);
			for len in [10, 11, 73, 74] {
				let reply = IpDiscoveryPacket::new(&bytes[..len]).unwrap();
				assert!(reply.get_address_raw().len() <= len - 8);
				assert!(reply.payload().is_empty());
				let _ = (reply.get_port(), reply.packet_size());
			}
		}
	}

	#[test]
	fn a_discovery_reply_holds_an_address_and_a_port() {
		let mut bytes = [0; IpDiscoveryPacket::const_packet_size()];
		let mut reply = MutableIpDiscoveryPacket::new(&mut bytes).unwrap();
		reply.set_pkt_type(IpDiscoveryType::Response);
		reply.set_length(70);
		reply.set_port(50_000);
		reply.get_address_raw_mut()[..7].copy_from_slice(b"1.2.3.4");
		assert_eq!(bytes[72..], 50_000_u16.to_be_bytes());
		let reply = IpDiscoveryPacket::new(&bytes).unwrap();
		assert_eq!(reply.get_pkt_type(), IpDiscoveryType::Response);
		assert_eq!(reply.get_address_raw().len(), 64);
		assert_eq!(reply.get_port(), 50_000);
	}
}
