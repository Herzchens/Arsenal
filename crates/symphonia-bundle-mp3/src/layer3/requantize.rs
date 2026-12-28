// Symphonia
// Copyright (c) 2019-2026 The Project Symphonia Developers.
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use symphonia_core::errors::{Result, decode_error};

use crate::common::FrameHeader;
use crate::lanes::{Eight, compiled_for_processor};

use super::{GranuleChannel, codebooks, common::*};

use std::cmp::min;
use std::{f32, f64};

use lazy_static::lazy_static;

use log::info;

/// The length of the `POW43` table.
const POW43_LEN: usize = 8207;

lazy_static! {
    /// Lookup table for computing x(i) = s(i)^(4/3) where s(i) is a decoded Huffman sample. The
    /// value of s(i) is bound between 0..8207.
    static ref POW43: Box<[f32; POW43_LEN]> = {
        let pow43: Vec<f32> = (0..POW43_LEN).map(|i| f32::powf(i as f32, 4.0 / 3.0)).collect();
        pow43.into_boxed_slice().try_into().expect("vec initialized to POW43_LEN")
    };
}

/// The least exponent in `POW2_QUARTERS`: the least global gain, the largest subblock gain, and the
/// largest scale factor (31, and 3 for the pre-emphasis) with the larger multiplier.
const POW2_QUARTERS_MIN: i32 = -210 - 8 * 7 - 4 * (31 + 3);

lazy_static! {
    /// Lookup table for 2^(0.25*i), from `POW2_QUARTERS_MIN` to the largest global gain.
    static ref POW2_QUARTERS: Vec<f32> = (POW2_QUARTERS_MIN..=255 - 210)
        .map(|i| f64::powf(2.0, 0.25 * f64::from(i)) as f32)
        .collect();
}

/// Calculates 2^(0.25*i).
#[inline(always)]
fn pow2_quarters(i: i32) -> f32 {
    POW2_QUARTERS[(i - POW2_QUARTERS_MIN) as usize]
}

/// The bits of a buffer from a position on.
struct Bits<'a> {
    buf: &'a [u8],
    /// The position of the next bit. It may be after the end of the buffer.
    pos: usize,
}

impl Bits<'_> {
    /// The next 57 bits or more, from the most significant bit. After the end of the buffer there
    /// are zeros.
    #[inline(always)]
    fn peek(&self) -> u64 {
        let at = self.pos >> 3;

        let bits = if let Some(bytes) = self.buf.get(at..at + 8) {
            u64::from_be_bytes(bytes.try_into().expect("slice is exactly 8 elements"))
        }
        else {
            let rest = self.buf.get(at..).unwrap_or_default();
            let mut bytes = [0; 8];
            bytes[..rest.len()].copy_from_slice(rest);
            u64::from_be_bytes(bytes)
        };

        bits << (self.pos & 7)
    }
}

/// Zero a sample buffer.
#[inline(always)]
pub(super) fn zero(buf: &mut [f32; 576]) {
    buf.fill(0.0);
}

compiled_for_processor! {
    /// Reads the Huffman coded spectral samples for a given channel in a granule from the bit `begin`
    /// of the main data into a provided sample buffer. Returns the number of decoded samples (the
    /// starting index of the rzero partition).
    ///
    /// Note, each spectral sample is raised to the (4/3)-rd power. This is not actually part of the
    /// Huffman decoding process, but, by converting the integer sample to floating point here we
    /// don't need to do pointless casting or use an extra buffer.
    pub(super) fn read_huffman_samples(
        main_data: &[u8],
        begin: usize,
        channel: &GranuleChannel,
        part3_bits: u32,
        buf: &mut [f32; 576],
    ) -> Result<usize> = read_samples;
}

#[inline(always)]
fn read_samples<V: Eight>(
    _: V::Proof,
    main_data: &[u8],
    begin: usize,
    channel: &GranuleChannel,
    part3_bits: u32,
    buf: &mut [f32; 576],
) -> Result<usize> {
    // If there are no Huffman code bits, zero all samples and return immediately.
    if part3_bits == 0 {
        buf.fill(0.0);
        return Ok(0);
    }

    // Dereference the POW43 table once per granule since there is a tiny overhead each time a
    // lazy_static is dereferenced that should be amortized over as many samples as possible.
    let pow43: &[f32; POW43_LEN] = &POW43;

    let mut bs = Bits { buf: main_data, pos: begin };
    let end = begin + part3_bits as usize;
    let mut i = 0;

    // There are two samples per big_value, therefore multiply big_values by 2 to get number of
    // samples in the big_value partition.
    let big_values_len = 2 * channel.big_values as usize;

    // There are up-to 3 regions in the big_value partition. Determine the sample index denoting the
    // end of each region (non-inclusive). Clamp to the end of the big_values partition.
    let regions: [usize; 3] = [
        min(channel.region1_start, big_values_len),
        min(channel.region2_start, big_values_len),
        min(576, big_values_len),
    ];

    // Iterate over each region in big_values.
    for (region_idx, region_end) in regions.iter().enumerate() {
        // Select the Huffman table based on the region's table select value.
        let table_select = channel.table_select[region_idx] as usize;

        // Tables 0..16 are all unique, while tables 16..24 and 24..32 each use one table but
        // differ in the number of linbits to use.
        let codebook = match table_select {
            0..=15 => &codebooks::CODEBOOK_TABLES[table_select],
            16..=23 => &codebooks::CODEBOOK_TABLES[16],
            24..=31 => &codebooks::CODEBOOK_TABLES[17],
            _ => unreachable!(),
        };

        let linbits = codebooks::CODEBOOK_LINBITS[table_select];

        // If the table for a region is empty, fill the region with zeros and move on to the next
        // region.
        if codebook.is_empty() {
            while i < *region_end {
                buf[i] = 0.0;
                i += 1;
                buf[i] = 0.0;
                i += 1;
            }
            continue;
        }

        // Otherwise, read the big_values.
        if linbits == 0 {
            // Two Huffman codes with up to 19 bits and their signs are in what is read at once.
            while i + 4 <= *region_end && bs.pos + 21 < end {
                let mut bits = bs.peek();

                for pair in buf[i..i + 4].as_chunks_mut().0 {
                    let len = read_pair(codebook, bits, pow43, pair);
                    bits <<= len;
                    bs.pos += len as usize;
                }

                i += 4;
            }
        }

        while i < *region_end && bs.pos < end {
            // Decode the next Huffman code.
            let mut bits = bs.peek();

            if linbits == 0 {
                let mut pair = [0f32; 2];
                bs.pos += read_pair(codebook, bits, pow43, &mut pair) as usize;
                buf[i..i + 2].copy_from_slice(&pair);
                i += 2;
                continue;
            }

            let code = codebook.find(bits);
            bits <<= code.len();
            bs.pos += code.len() as usize;

            // In the big_values partition, each Huffman code decodes to two sample, x and y. Each
            // sample being 4-bits long.
            for mut x in [code.x(), code.y()] {
                // If x is saturated (it is at the maximum possible value), then read linbits more
                // bits and add it to the sample.
                if x == 15 {
                    x += (bits >> (64 - linbits)) as usize;
                    bits <<= linbits;
                    bs.pos += linbits as usize;
                }

                // If the sample is not 0, the next bit is the sign bit. If the sign bit is 1, then
                // the sample should be negative. The value of the sample is raised to the (4/3)
                // power.
                buf[i] = with_sign(pow43[x], x, bits);
                bits <<= u32::from(x > 0);
                bs.pos += usize::from(x > 0);
                i += 1;
            }
        }
    }

    let quads = &codebooks::QUADS_TABLES[usize::from(channel.count1table_select)];

    // Read the count1 partition.
    while i <= 572 && bs.pos < end {
        // In the count1 partition, each Huffman code decodes to 4 samples: v, w, x, and y.
        // Each sample is 1-bit long (1 or 0).
        //
        // For each 1-bit sample, if it is 0, then the dequantized sample value is 0 as well. If
        // the 1-bit sample is 1, then a sign bit is read. The dequantized sample is then either
        // +/-1.0 depending on the sign bit.
        let mut bits = bs.peek();

        // As many as are in what is read at once.
        for _ in 0..5 {
            let quad = quads.find(bits);

            for (out, sample) in buf[i..i + 4].iter_mut().zip(quad.samples) {
                *out = f32::from(sample);
            }

            bits <<= quad.len;
            bs.pos += usize::from(quad.len);
            i += 4;

            if i > 572 || bs.pos >= end {
                break;
            }
        }
    }

    // The bits after the end of the main data are not there.
    if bs.pos.max(end) > 8 * main_data.len() {
        return decode_error("mpa: huffman decode overrun");
    }

    // Any extra "stuffing" bits are ignored: the caller knows where the next granule begins.

    // Word on the street is that some encoders are poor at "stuffing" bits, resulting in part3_len
    // being ever so slightly too large. This causes the Huffman decode loop to decode the next few
    // bits as spectral samples. However, these bits are actually random data and are not real
    // samples, therefore, undo them! The caller will be reponsible for re-aligning the bitstream
    // reader. Candy Pop confirms this.
    if bs.pos > end && i > big_values_len {
        info!("count1 overrun, malformed bitstream");
        i -= 4;
    }
    else if bs.pos > end {
        // It seems that most other decoders don't undo overruns of the big values. We'll just print
        // a message for now.
        info!("big_values overrun, malformed bitstream");
    }

    // The final partition after the count1 partition is the rzero partition. Samples in this
    // partition are all 0.
    buf[i..].fill(0.0);

    Ok(i)
}

/// Reads the two samples of a Huffman code that has no linbits, and their signs, from the most
/// significant bit of `bits` on. Returns the number of bits.
#[inline(always)]
fn read_pair(
    codebook: &codebooks::Codebook,
    bits: u64,
    pow43: &[f32; POW43_LEN],
    pair: &mut [f32; 2],
) -> u32 {
    let code = codebook.find(bits);
    let (x, y) = (code.x(), code.y());

    let bits = bits << code.len();
    pair[0] = with_sign(pow43[x], x, bits);

    let bits = bits << u32::from(x > 0);
    pair[1] = with_sign(pow43[y], y, bits);

    code.len() + u32::from(x > 0) + u32::from(y > 0)
}

/// Negates `value` if the most significant bit of `bits` is set, unless the sample `x` is 0: then
/// that bit is no sign.
#[inline(always)]
fn with_sign(value: f32, x: usize, bits: u64) -> f32 {
    let sign = (bits >> 63) as u32 & u32::from(x > 0);
    f32::from_bits(value.to_bits() | sign << 31)
}

/// Requantize long block samples in `buf`.
fn requantize_long(channel: &GranuleChannel, bands: &[usize], buf: &mut [f32; 576]) {
    // For long blocks dequantization and scaling is governed by the following equation:
    //
    //                     xr(i) = s(i)^(4/3) * 2^(0.25*A) * 2^(-B)
    // where:
    //       s(i) is the decoded Huffman sample
    //      xr(i) is the dequantized sample
    // and:
    //      A = global_gain[gr] - 210
    //      B = scalefac_multiplier * (scalefacs[gr][ch][sfb] + (preflag[gr] * pretab[sfb]))
    //
    // Note: The samples in buf are the result of s(i)^(4/3) for each sample i.
    debug_assert!(bands.len() <= 23);

    // The preemphasis table is from table B.6 in ISO/IEC 11172-3.
    const PRE_EMPHASIS: [u8; 22] =
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 3, 3, 3, 2, 0];

    // Calculate A, it is constant for the entire requantization.
    let a = i32::from(channel.global_gain) - 210;

    let scalefac_shift = if channel.scalefac_scale { 2 } else { 1 };

    // Requantize each scale-factor band in buf.
    for (i, (start, end)) in bands.iter().zip(&bands[1..]).enumerate() {
        // Do not requantize bands starting after the rzero sample since all samples from there on
        // are 0.
        if *start >= channel.rzero {
            break;
        }

        // Lookup the pre-emphasis amount if required.
        let pre_emphasis = if channel.preflag { PRE_EMPHASIS[i] } else { 0 };

        // Calculate B.
        let b = i32::from((channel.scalefacs[i] + pre_emphasis) << scalefac_shift);

        // Calculate 2^(0.25*A) * 2^(-B). This can be rewritten as 2^{ 0.25 * (A - 4 * B) }.
        // Since scalefac_shift was multiplies by 4 above, the final equation becomes
        // 2^{ 0.25 * (A - B) }.
        let pow2ab = pow2_quarters(a - b);

        // Calculate the ending sample index for the scale-factor band, clamping it to the length of
        // the sample buffer.
        let band_end = min(*end, channel.rzero);

        // The sample buffer contains s(i)^(4/3), now multiply in 2^(0.25*A) * 2^(-B) to get xr(i).
        for sample in &mut buf[*start..band_end] {
            *sample *= pow2ab;
        }
    }
}

/// Requantize short block samples in `buf` starting at scale-factor band `sfb_init`.
fn requantize_short(
    channel: &GranuleChannel,
    bands: &[usize],
    switch: usize,
    buf: &mut [f32; 576],
) {
    // For short blocks dequantization and scaling is governed by the following equation:
    //
    //                     xr(i) = s(i)^(4/3) * 2^(0.25*A) * 2^(-B)
    // where:
    //       s(i) is the decoded Huffman sample
    //      xr(i) is the dequantized sample
    // and:
    //      A = global_gain[gr] - 210 - (8 * subblock_gain[gr][win])
    //      B = scalefac_multiplier * scalefacs[gr][ch][sfb][win]
    //
    // Note: The samples in buf are the result of s(i)^(4/3) for each sample i.
    debug_assert!(bands.len() <= 40);

    // Calculate the window-independant part of A: global_gain[gr] - 210.
    let gain = i32::from(channel.global_gain) - 210;

    // Calculate A for each window.
    let a = [
        gain - 8 * i32::from(channel.subblock_gain[0]),
        gain - 8 * i32::from(channel.subblock_gain[1]),
        gain - 8 * i32::from(channel.subblock_gain[2]),
    ];

    // Likweise, the scalefac_multiplier is constant for the granule. The actual scale is multiplied
    // by 4 to combine the two pow2 operations into one by adding the exponents. The sum of the
    // exponent is multiplied by 0.25 so B must be multiplied by 4 to counter the quartering. A
    // bitshift operation is used for the actual multiplication, so scalefac_multiplier is named
    // scalefac_shift in this case.
    let scalefac_shift = if channel.scalefac_scale { 2 } else { 1 };

    for (i, (start, end)) in bands.iter().zip(&bands[1..]).enumerate() {
        // Do not requantize bands starting after the rzero sample since all samples from there on
        // are 0.
        if *start >= channel.rzero {
            break;
        }

        // Calculate B.
        let b = i32::from(channel.scalefacs[switch + i] << scalefac_shift);

        // Calculate 2^(0.25*A) * 2^(-B). This can be rewritten as 2^{ 0.25 * (A - 4 * B) }.
        // Since scalefac_shift multiplies by 4 above, the final equation becomes
        // 2^{ 0.25 * (A - B) }.
        let pow2ab = pow2_quarters(a[i % 3] - b);

        // Clamp the ending sample index to the rzero sample index. Since samples starting from
        // rzero are 0, there is no point in requantizing them.
        let win_end = min(*end, channel.rzero);

        // The sample buffer contains s(i)^(4/3), now multiply in 2^(0.25*A) * 2^(-B) to get
        // xr(i).
        for sample in &mut buf[*start..win_end] {
            *sample *= pow2ab;
        }
    }
}

/// Requantize samples in `buf` regardless of block type.
pub(super) fn requantize(header: &FrameHeader, channel: &GranuleChannel, buf: &mut [f32; 576]) {
    match channel.block_type {
        BlockType::Short { is_mixed: false } => {
            requantize_short(channel, &SFB_SHORT_BANDS[header.sample_rate_idx], 0, buf);
        }
        BlockType::Short { is_mixed: true } => {
            // A mixed block is a combination of a long block and short blocks. The first few scale
            // factor bands, and thus samples, belong to a single long block, while the remaining
            // bands and samples belong to short blocks. Therefore, requantization for mixed blocks
            // can be decomposed into short and long block requantizations.
            //
            // As per ISO/IEC 11172-3, the short scale factor band at which the long block ends and
            // the short blocks begin is denoted by switch_point_s.
            let bands = SFB_MIXED_BANDS[header.sample_rate_idx];
            let switch = SFB_MIXED_SWITCH_POINT[header.sample_rate_idx];

            requantize_long(channel, &bands[..switch], buf);
            requantize_short(channel, &bands[switch..], switch, buf);
        }
        _ => {
            requantize_long(channel, &SFB_LONG_BANDS[header.sample_rate_idx], buf);
        }
    }
}
