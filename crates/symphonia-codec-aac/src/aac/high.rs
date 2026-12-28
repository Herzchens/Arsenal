// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The upper half of the spectrum of HE-AAC, and the stereo image of HE-AAC v2, from what the
//! fill elements of an AAC-LC stream carry for them.

use rusty_aac::sbr;
use symphonia_core::audio::{AudioBuffer, AudioMut, AudioSpec, Channels, Position};

use crate::aac::cpe::ChannelPair;

/// Samples per channel in a frame of the core.
const CORE_FRAME: usize = 1024;

/// The channel elements of a stream.
pub struct HighBands {
    core_rate: u32,
    rate: u32,
    mono: bool,
    elements: Vec<Element>,
}

#[derive(Default)]
struct Element {
    /// The fill element of this frame.
    fill: Vec<u8>,
    band: Option<sbr::HighBand>,
}

impl HighBands {
    /// For a core of `channels` at `core_rate`. The output has the `signalled` rate, or else twice
    /// that of the core. Only the same as the core's and twice as much exist.
    pub fn new(core_rate: u32, channels: usize, signalled: Option<u32>) -> Self {
        let rate = if signalled == Some(core_rate) { core_rate } else { 2 * core_rate };
        Self { core_rate, rate, mono: channels == 1, elements: Vec::new() }
    }

    /// A buffer for a frame. Mono becomes stereo: only later frames may tell that it is.
    pub fn output(&self, core: Channels) -> AudioBuffer<f32> {
        let channels = if self.mono {
            Channels::Positioned(Position::FRONT_LEFT | Position::FRONT_RIGHT)
        }
        else {
            core
        };
        let frames = CORE_FRAME * (self.rate / self.core_rate) as usize;
        AudioBuffer::new(AudioSpec::new(self.rate, channels), frames)
    }

    pub fn next_frame(&mut self) {
        for element in &mut self.elements {
            element.fill.clear();
        }
    }

    /// Where the fill element of the `n`th channel element goes.
    pub fn fill(&mut self, n: usize) -> &mut Vec<u8> {
        let fill = &mut self.element(n).fill;
        fill.clear();
        fill
    }

    /// Completes what the core has put at the front of the channels of `pair`, the `n`th element.
    pub fn synth_audio(&mut self, n: usize, pair: &ChannelPair, buf: &mut AudioBuffer<f32>) {
        let (core_rate, rate) = (self.core_rate, self.rate);
        let channels = match (pair.is_pair, self.mono) {
            (true, _) => sbr::Channels::Pair,
            (false, true) => sbr::Channels::Parametric,
            (false, false) => sbr::Channels::Single,
        };
        let Element { fill, band } = self.element(n);
        let band = band.get_or_insert_with(|| sbr::HighBand::new(channels, core_rate, rate));
        let fill = (!fill.is_empty()).then_some(&fill[..]);
        if channels == sbr::Channels::Single {
            let plane = buf.plane_mut(pair.channel).expect("channel index is valid");
            band.process(fill, plane, &mut []);
        }
        else {
            let (left, right) = buf
                .plane_pair_mut(pair.channel, pair.channel + 1)
                .expect("channel and channel+1 indices are valid");
            band.process(fill, left, right);
        }
    }

    /// Forgets the audio so far.
    pub fn reset(&mut self) {
        self.elements.clear();
    }

    fn element(&mut self, n: usize) -> &mut Element {
        if self.elements.len() <= n {
            self.elements.resize_with(n + 1, Element::default);
        }
        &mut self.elements[n]
    }
}
