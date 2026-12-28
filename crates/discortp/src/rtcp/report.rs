//! The two reports, and the blocks they are made of.

use crate::{
	rtcp::RtcpType,
	view::{packet, U24},
};

packet! {
	/// Sender report, containing jitter, reception, timing and volume information.
	///
	/// See the relevant [RTP RFC section](https://tools.ietf.org/html/rfc3550#section-6.4.1).
	/// Main payload body is a [`SenderInfoPacket`] block followed by [`rx_report_count`] x [`ReportBlockPacket`].
	///
	/// A description of fields:
	///
	/// ## `version`
	/// RTP version. Should be `2`.
	///
	/// ## `padding`
	/// Packet contains padding octets which are not part of the payload, but
	/// who are counted in [`length`]. The last byte of the payload contains the
	/// count of bytes to be ignored from the end (including itself).
	///
	/// ## `rx_report_count`
	/// Number of [`ReportBlockPacket`]s contained. May be `0`.
	///
	/// ## `packet_type`
	/// Must be [`RtcpType::SenderReport`].
	///
	/// ## `pkt_length`
	/// Length of this RTCP packet in 32-bit words, minus one.
	/// Includes header and padding. `0` is valid for compound RTCP packets.
	///
	/// ## `ssrc`
	/// SSRC for the source of this packet.
	///
	/// ## `payload`
	/// Bytes of the RTCP body.
	///
	/// [`SenderInfoPacket`]: struct.SenderInfoPacket.html
	/// [`rx_report_count`]: #method.get_rx_report_count
	/// [`ReportBlockPacket`]: struct.ReportBlockPacket.html
	/// [`length`]: #method.get_pkt_length
	/// [`RtcpType::SenderReport`]: ../enum.RtcpType.html#variant.SenderReport
	SenderReportPacket, MutableSenderReportPacket, 8;
	payload: |_: &[u8]| 8, usize::MAX;
	bits get_version set_version: 0 >> 6 & 0b11, u8, |n| n, |n| n;
	bits get_padding set_padding: 0 >> 5 & 0b1, u8, |n| n, |n| n;
	bits get_rx_report_count set_rx_report_count: 0 >> 0 & 0b1_1111, u8, |n| n, |n| n;
	be u8, get_packet_type set_packet_type: |_: &[u8]| 1, RtcpType, RtcpType::new, |t: RtcpType| t.code();
	be u16, get_pkt_length set_pkt_length: |_: &[u8]| 2, u16, |n| n, |n| n;
	be u32, get_ssrc set_ssrc: |_: &[u8]| 4, u32, |n| n, |n| n;
}

packet! {
	/// Receiver report, containing jitter and reception information.
	///
	/// See the relevant [RTP RFC section](https://tools.ietf.org/html/rfc3550#section-6.4.2).
	/// Main payload body is [`rx_report_count`] x [`ReportBlockPacket`].
	///
	/// A description of fields:
	///
	/// ## `version`
	/// RTP version. Should be `2`.
	///
	/// ## `padding`
	/// Packet contains padding octets which are not part of the payload, but
	/// who are counted in [`length`]. The last byte of the payload contains the
	/// count of bytes to be ignored from the end (including itself).
	///
	/// ## `rx_report_count`
	/// Number of [`ReportBlockPacket`]s contained. May be `0`.
	///
	/// ## `packet_type`
	/// Must be [`RtcpType::SenderReport`].
	///
	/// ## `pkt_length`
	/// Length of this RTCP packet in 32-bit words, minus one.
	/// Includes header and padding. `0` is valid for compound RTCP packets.
	///
	/// ## `ssrc`
	/// SSRC for the source of this packet.
	///
	/// ## `payload`
	/// Bytes of the RTCP body.
	///
	/// [`SenderInfoPacket`]: struct.SenderInfoPacket.html
	/// [`rx_report_count`]: #method.get_rx_report_count
	/// [`ReportBlockPacket`]: struct.ReportBlockPacket.html
	/// [`length`]: #method.get_pkt_length
	/// [`RtcpType::SenderReport`]: ../enum.RtcpType.html#variant.SenderReport
	ReceiverReportPacket, MutableReceiverReportPacket, 8;
	payload: |_: &[u8]| 8, usize::MAX;
	bits get_version set_version: 0 >> 6 & 0b11, u8, |n| n, |n| n;
	bits get_padding set_padding: 0 >> 5 & 0b1, u8, |n| n, |n| n;
	bits get_rx_report_count set_rx_report_count: 0 >> 0 & 0b1_1111, u8, |n| n, |n| n;
	be u8, get_packet_type set_packet_type: |_: &[u8]| 1, RtcpType, RtcpType::new, |t: RtcpType| t.code();
	be u16, get_pkt_length set_pkt_length: |_: &[u8]| 2, u16, |n| n, |n| n;
	be u32, get_ssrc set_ssrc: |_: &[u8]| 4, u32, |n| n, |n| n;
}

packet! {
	/// Sender Info block in a [`SenderReportPacket`].
	///
	/// A description of fields:
	///
	/// ## `ntp_timestamp_{second,fraction}`
	/// Wallclock time when this report was sent.
	///
	/// ## `rtp_timestamp`
	/// The above timestamp, converted to use the same units/offset
	/// as the timestamps appearing in RTP packets.
	///
	/// ## `pkt_count`
	/// Total number of packets sent by this sender since the start of the session.
	///
	/// Should be reset if SSRC changes.
	///
	/// ## `byte_count`
	/// Total number of *payload* bytes/octets sent by this sender.
	///
	/// Should be reset if SSRC changes.
	///
	/// ## `payload`
	/// Remainder of the packet.
	///
	/// [`SenderReportPacket`]: struct.SenderReportPacket.html
	/// [`rx_report_count`]: #method.get_rx_report_count
	/// [`ReportBlockPacket`]: struct.ReportBlockPacket.html
	/// [`length`]: #method.get_pkt_length
	/// [`RtcpType::SenderReport`]: ../enum.RtcpType.html#variant.SenderReport
	SenderInfoPacket, MutableSenderInfoPacket, 20;
	payload: |_: &[u8]| 20, usize::MAX;
	be u32, get_ntp_timestamp_second set_ntp_timestamp_second: |_: &[u8]| 0, u32, |n| n, |n| n;
	be u32, get_ntp_timestamp_fraction set_ntp_timestamp_fraction: |_: &[u8]| 4, u32, |n| n, |n| n;
	be u32, get_rtp_timestamp set_rtp_timestamp: |_: &[u8]| 8, u32, |n| n, |n| n;
	be u32, get_pkt_count set_pkt_count: |_: &[u8]| 12, u32, |n| n, |n| n;
	be u32, get_byte_count set_byte_count: |_: &[u8]| 16, u32, |n| n, |n| n;
}

packet! {
	/// Report block in a [`SenderReportPacket`] or [`ReceiverReportPacket`].
	///
	/// A description of fields:
	///
	/// ## `ssrc`
	/// SSRC of stream which this report concerns.
	///
	/// ## `fraction_lost`
	/// Packet loss as a fixed-point number (*i.e.*, n => n/256).
	///
	/// ## `cumulative_pkts_lost`
	/// Total number of packets from this SSRC that have been lost since
	/// reception began.
	///
	/// ## `cycles`
	/// Number of times the source's sequence number has wrapped past its
	/// starting value.
	///
	/// Part of the "extended highest sequence number received".
	///
	/// ## `sequence`
	/// Highest sequence number observed from this source.
	///
	/// Part of the "extended highest sequence number received".
	///
	/// ## `interarrival_jitter`
	/// Estimated variance of RTP interarrival times.
	///
	/// See p.40 of [the RFC] for the algorithm used to calculate this.
	///
	/// ## `last_sr_timestamp`
	/// Middle 32 bits of the NTP timestamp of the most recent sender report
	/// from this SSRC.
	///
	/// Will be `0` if no report has been observed.
	///
	/// ## `last_sr_delay`
	/// Delay in fractions of a second (*i.e.*,`n/65536`) since the last sender report
	/// from this SSRC was received.
	///
	/// Set to `0` *iff.* no send report is observed
	///
	/// ## `payload`
	/// Remainder of the packet.
	///
	/// [`SenderReportPacket`]: struct.SenderReportPacket.html
	/// [`ReceiverReportPacket`]: struct.ReceiverReportPacket.html
	/// [`rx_report_count`]: #method.get_rx_report_count
	/// [`ReportBlockPacket`]: struct.ReportBlockPacket.html
	/// [`length`]: #method.get_pkt_length
	/// [`RtcpType::SenderReport`]: ../enum.RtcpType.html#variant.SenderReport
	/// [the RFC]: https://tools.ietf.org/html/rfc3550
	ReportBlockPacket, MutableReportBlockPacket, 24;
	payload: |_: &[u8]| 24, usize::MAX;
	be u32, get_ssrc set_ssrc: |_: &[u8]| 0, u32, |n| n, |n| n;
	be u8, get_fraction_lost set_fraction_lost: |_: &[u8]| 4, u8, |n| n, |n| n;
	be U24, get_cumulative_pkts_lost set_cumulative_pkts_lost: |_: &[u8]| 5, u32, |n: U24| n.0, U24;
	be u16, get_cycles set_cycles: |_: &[u8]| 8, u16, |n| n, |n| n;
	be u16, get_sequence set_sequence: |_: &[u8]| 10, u16, |n| n, |n| n;
	be u32, get_interarrival_jitter set_interarrival_jitter: |_: &[u8]| 12, u32, |n| n, |n| n;
	be u32, get_last_sr_timestamp set_last_sr_timestamp: |_: &[u8]| 16, u32, |n| n, |n| n;
	be u32, get_last_sr_delay set_last_sr_delay: |_: &[u8]| 20, u32, |n| n, |n| n;
}
