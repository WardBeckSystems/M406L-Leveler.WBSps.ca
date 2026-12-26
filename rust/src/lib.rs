// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! M406L, the Leveler: a slow AGC (Automatic Gain Control). Commentators, callers, remote guests and IFB (Interruptible Foldback) returns arrive at every level; the
//! M406L rides each to a loudness target in seconds, so the faders start from the same place.
//!
//! The M406 Compressor Limiter family, L for leveler (DSP (Digital Signal Processing) Modules Audit 2026-12-13, 2026|59, item 1.4,
//! XTM.WBSps.ca#119; user, 2026-12-13: "use WBS catalogue model numbers", "each deserves its own repository"). This repository's
//! DSP, wrapped as an insert by Ward-Beck-Plugin-Core (`inserts/src/repo_modules.rs`) and run by the Audio Tap's
//! racks; the face stands in the XTM (Ward-Beck XTM console)'s LEVEL rack (DYNAMICS ▸ LEVEL).
//!
//! The signal:
//!
//! 1. The input is K-weighted (BS.1770-4: the head's shelf and the RLB (Revised Low-frequency B-weighting) high pass; the same filters as the meters of
//!    MXL-Explorer.WBSps.ca `rust/src/loudness.rs`), all channels summed (5.1: LFE (Low-Frequency Effects) left out, surrounds +1.5 decibels).
//! 2. Every 100 milliseconds block: the momentary loudness (the last 400 milliseconds). Below GATE (−70 … −30 LUFS (Loudness Units relative to Full Scale), default −50) the
//!    block is a pause: it is left out and the gain holds. Why: in a pause, an AGC would lift the room tone.
//! 3. The short-term loudness: the mean of the last 30 blocks that passed the gate (3 seconds of programme; fewer at the
//!    start, so a new talker is read in the first 400 milliseconds).
//! 4. The gain it wants: TARGET (−24 … −16 LUFS) − that loudness, within ±`MAX GAIN` (0 … 15 decibels).
//! 5. The gain moves to it, in decibels, one pole: RISE (1 … 30 seconds) when it goes up, FALL (1 … 30 seconds) when it comes down.
//! 6. The gain element: the gain ramps sample by sample across each block (no zipper), the same on every channel.
//!
//! IN out: straight through; the gain is kept for when it goes back in.
//!
//! Why feed-forward (it measures its input, not its output): the gain it wants is known at once, so the time to
//! settle is RISE / FALL alone, and a pause cannot pump it.

use serde_json::{json, Map, Value};
use std::collections::VecDeque;

/// TARGET, LUFS: lowest and highest. Why: `set` checks each control against its range, and the face draws them.
pub const TARGET_LUFS: (f32, f32) = (-24.0, -16.0);
/// `MAX GAIN`, decibels: the most it lifts or cuts.
pub const MAXIMUM_GAIN_DECIBELS: (f32, f32) = (0.0, 15.0);
/// RISE, s: how fast the gain goes up.
pub const RISE_SECONDS: (f32, f32) = (1.0, 30.0);
/// FALL, s: how fast the gain comes down.
pub const FALL_SECONDS: (f32, f32) = (1.0, 30.0);
/// GATE, LUFS: quieter than this is a pause, and the gain holds.
pub const GATE_LUFS: (f32, f32) = (-70.0, -30.0);
/// The short-term window, in 100 milliseconds blocks (3 seconds, BS.1770 / EBU (European Broadcasting Union) R 128). Why: a leveler follows the talker, not the syllable.
const SHORT_BLOCKS: usize = 30;
/// The momentary window, in blocks (400 milliseconds). Why: the gate judges a block by the last 400 milliseconds, so one quiet block inside a word is not a pause.
const MOMENTARY_BLOCKS: usize = 4;

/// Why: a flag setting, checked (the insert grammar of Ward-Beck-Plugin-Core).
fn flag(key: &str, value: &Value) -> Result<bool, String> {
    value.as_bool().ok_or_else(|| format!("{key} must be true or false"))
}

/// Why: a number setting, checked against the panel's range.
fn number(key: &str, value: &Value, (lowest, highest): (f32, f32)) -> Result<f32, String> {
    let number = value.as_f64().ok_or_else(|| format!("{key} must be a number"))? as f32;
    if !(lowest..=highest).contains(&number) {
        return Err(format!("{key} must be {lowest} … {highest}"));
    }
    Ok(number)
}

/// One biquad, direct form II transposed, in f64. Why: the K-weighting is two of them; f64 keeps the 38 hertz high pass stable.
#[derive(Clone, Copy, Debug, Default)]
struct Biquad {
    feedforward: [f64; 3],
    feedback: [f64; 2],
    state: [f64; 2],
}

impl Biquad {
    /// Filters one sample.
    #[inline]
    fn run(&mut self, input: f64) -> f64 {
        let output = self.feedforward[0] * input + self.state[0];
        self.state[0] = self.feedforward[1] * input - self.feedback[0] * output + self.state[1];
        self.state[1] = self.feedforward[2] * input - self.feedback[1] * output;
        output
    }
}

/// The two K-weighting stages at `sample_rate`, from the analogue prototypes fitted to BS.1770's 48 kilohertz values. Why: any rate
/// reads as 48 kilohertz does (the same derivation as MXL-Explorer's loudness.rs).
fn weighting_filters(sample_rate: f64) -> [Biquad; 2] {
    let (centre_frequency, gain_decibels, quality_factor) = (1_681.974_450_955_533, 3.999_843_853_973_347, 0.707_175_236_955_419_6);
    let prewarped = (std::f64::consts::PI * centre_frequency / sample_rate).tan();
    let high_gain = 10f64.powf(gain_decibels / 20.0);
    let band_gain = high_gain.powf(0.499_666_774_154_541_6);
    let normaliser = 1.0 + prewarped / quality_factor + prewarped * prewarped;
    let shelf = Biquad { feedforward: [(high_gain + band_gain * prewarped / quality_factor + prewarped * prewarped) / normaliser, 2.0 * (prewarped * prewarped - high_gain) / normaliser, (high_gain - band_gain * prewarped / quality_factor + prewarped * prewarped) / normaliser], feedback: [2.0 * (prewarped * prewarped - 1.0) / normaliser, (1.0 - prewarped / quality_factor + prewarped * prewarped) / normaliser], state: [0.0; 2] };
    let (centre_frequency, quality_factor) = (38.135_470_876_024_44, 0.500_327_037_323_877_3);
    let prewarped = (std::f64::consts::PI * centre_frequency / sample_rate).tan();
    let normaliser = 1.0 + prewarped / quality_factor + prewarped * prewarped;
    let high_pass = Biquad { feedforward: [1.0, -2.0, 1.0], feedback: [2.0 * (prewarped * prewarped - 1.0) / normaliser, (1.0 - prewarped / quality_factor + prewarped * prewarped) / normaliser], state: [0.0; 2] };
    [shelf, high_pass]
}

/// The weight of each channel. Why: BS.1770 leaves out the LFE of a 5.1 flow and gives the surrounds +1.5 decibels.
fn weight(channel: usize, channel_count: usize) -> f64 {
    match (channel_count, channel) {
        (6, 3) => 0.0,
        (6, 4) | (6, 5) => 1.41,
        _ => 1.0,
    }
}

/// Loudness in LUFS of a K-weighted mean square (BS.1770 equation 2). Why: the windows hold mean squares.
pub fn lufs(mean_square: f64) -> f64 {
    if mean_square > 0.0 {
        -0.691 + 10.0 * mean_square.log10()
    } else {
        f64::NEG_INFINITY
    }
}

/// The M406L: its controls, the loudness measure, the gain and the meters.
pub struct M406L {
    insert: bool,
    target_lufs: f32,
    maximum_gain_decibels: f32,
    rise_seconds: f32,
    fall_seconds: f32,
    gate_lufs: f32,
    /// what the filters are made for: rate, channels
    shape: (u32, usize),
    filters: Vec<[Biquad; 2]>,
    block_length: usize,
    accumulated_square: f64,
    accumulated_samples: usize,
    momentary: VecDeque<f64>,
    short: VecDeque<f64>,
    short_sum: f64,
    /// the gain in decibels, moved once a block; `linear_gain` follows it sample by sample
    gain_decibels: f32,
    linear_gain: f32,
    step: f32,
    in_lufs: f64,
    held: bool,
}

impl Default for M406L {
    fn default() -> M406L {
        M406L::new()
    }
}

impl M406L {
    /// In, TARGET −23 LUFS (EBU R 128), `MAX GAIN` 15 decibels, RISE 3 seconds, FALL 3 seconds, GATE −50 LUFS.
    pub fn new() -> M406L {
        M406L {
            insert: true,
            target_lufs: -23.0,
            maximum_gain_decibels: 15.0,
            rise_seconds: 3.0,
            fall_seconds: 3.0,
            gate_lufs: -50.0,
            shape: (0, 0),
            filters: Vec::new(),
            block_length: 4800,
            accumulated_square: 0.0,
            accumulated_samples: 0,
            momentary: VecDeque::with_capacity(MOMENTARY_BLOCKS + 1),
            short: VecDeque::with_capacity(SHORT_BLOCKS + 1),
            short_sum: 0.0,
            gain_decibels: 0.0,
            linear_gain: 1.0,
            step: 0.0,
            in_lufs: f64::NEG_INFINITY,
            held: false,
        }
    }

    /// Makes the filters again when the rate or the channel count changed. Why: `process` must not allocate in the
    /// steady state; a new source is rare. The gain is kept (a new feed of the same talker starts where it was).
    fn shape(&mut self, rate: u32, channel_count: usize) {
        if (rate, channel_count) == self.shape {
            return;
        }
        self.shape = (rate, channel_count);
        self.filters = vec![weighting_filters(rate as f64); channel_count];
        self.block_length = ((rate as f64 / 10.0).round() as usize).max(1);
        self.accumulated_square = 0.0;
        self.accumulated_samples = 0;
        self.momentary.clear();
        self.short.clear();
        self.short_sum = 0.0;
    }

    /// Ends a 100 milliseconds block: the gate, the short-term loudness, the gain it wants, one step of RISE / FALL, and the
    /// ramp of the gain element over the next block.
    fn block(&mut self) {
        let mean_square = self.accumulated_square / self.accumulated_samples.max(1) as f64;
        self.accumulated_square = 0.0;
        self.accumulated_samples = 0;
        if self.momentary.len() == MOMENTARY_BLOCKS {
            self.momentary.pop_front();
        }
        self.momentary.push_back(mean_square);
        let momentary_lufs = lufs(self.momentary.iter().sum::<f64>() / self.momentary.len() as f64);
        self.held = momentary_lufs < self.gate_lufs as f64;
        if !self.held {
            if self.short.len() == SHORT_BLOCKS {
                self.short_sum -= self.short.pop_front().unwrap_or(0.0);
            }
            self.short.push_back(mean_square);
            self.short_sum += mean_square;
            if self.short.len() == 1 || self.short.len() % SHORT_BLOCKS == 0 {
                // made again from the blocks now and then, so no rounding piles up
                self.short_sum = self.short.iter().sum();
            }
        }
        if !self.short.is_empty() {
            self.in_lufs = lufs(self.short_sum.max(0.0) / self.short.len() as f64);
        }
        if !self.held && self.in_lufs.is_finite() {
            let want = (self.target_lufs - self.in_lufs as f32).clamp(-self.maximum_gain_decibels, self.maximum_gain_decibels);
            let time_constant = if want > self.gain_decibels { self.rise_seconds } else { self.fall_seconds };
            self.gain_decibels += (want - self.gain_decibels) * (1.0 - (-0.1 / time_constant).exp());
        }
        self.gain_decibels = self.gain_decibels.clamp(-self.maximum_gain_decibels, self.maximum_gain_decibels);
        let next = 10f32.powf(self.gain_decibels / 20.0);
        self.step = (next - self.linear_gain) / self.block_length as f32;
    }

    /// Levels `channels` in place (planar). No allocation in the steady state.
    pub fn process(&mut self, sample_rate: u32, channels: &mut [&mut [f32]]) {
        if sample_rate == 0 || channels.is_empty() {
            return;
        }
        if !self.insert {
            return;
        }
        self.shape(sample_rate, channels.len());
        let channel_count = channels.len();
        let frames = channels.iter().map(|channel| channel.len()).min().unwrap_or(0);
        for frame in 0..frames {
            let mut sum = 0.0;
            for channel in 0..channel_count {
                let sample = channels[channel][frame] as f64;
                let filter = &mut self.filters[channel];
                let shelved = filter[0].run(sample);
                let weighted = filter[1].run(shelved);
                sum += weight(channel, channel_count) * weighted * weighted;
            }
            self.accumulated_square += sum;
            self.accumulated_samples += 1;
            self.linear_gain += self.step;
            for channel in channels.iter_mut() {
                channel[frame] *= self.linear_gain;
            }
            if self.accumulated_samples == self.block_length {
                self.block();
            }
        }
    }

    /// The controls as JSON (JavaScript Object Notation). Why: the face and the API (Application Programming Interface) read them.
    pub fn settings(&self) -> Value {
        json!({"insert": self.insert, "target_lufs": self.target_lufs, "max_gain_db": self.maximum_gain_decibels, "rise_s": self.rise_seconds, "fall_s": self.fall_seconds, "gate_lufs": self.gate_lufs})
    }

    /// Changes the controls named in `changes`, each checked; nothing changes when one is wrong. Why: the insert grammar.
    pub fn set(&mut self, changes: &Map<String, Value>) -> Result<(), String> {
        let mut values = (self.insert, self.target_lufs, self.maximum_gain_decibels, self.rise_seconds, self.fall_seconds, self.gate_lufs);
        for (key, value) in changes {
            match key.as_str() {
                "insert" => values.0 = flag(key, value)?,
                "target_lufs" => values.1 = number(key, value, TARGET_LUFS)?,
                "max_gain_db" => values.2 = number(key, value, MAXIMUM_GAIN_DECIBELS)?,
                "rise_s" => values.3 = number(key, value, RISE_SECONDS)?,
                "fall_s" => values.4 = number(key, value, FALL_SECONDS)?,
                "gate_lufs" => values.5 = number(key, value, GATE_LUFS)?,
                _ => return Err(format!("M406L has no control {key}")),
            }
        }
        (self.insert, self.target_lufs, self.maximum_gain_decibels, self.rise_seconds, self.fall_seconds, self.gate_lufs) = values;
        Ok(())
    }

    /// Gives each meter of `meters` by name, as a number (a flag 0 or 1; no reading: NaN, not a number), without
    /// building JSON (JavaScript Object Notation).
    ///
    /// Why: a plugin reads the meters on its audio thread, which must not allocate (WBSps.ca-Site-building-tools#43).
    pub fn read_meters(&self, visit: &mut dyn FnMut(&'static str, f32)) {
        let round_tenth = |value: f64| (value * 10.0).round() / 10.0;
        let has = self.in_lufs.is_finite();
        let out = self.in_lufs + self.gain_decibels as f64;
        let reading = |shown: bool, value: f64| if shown { round_tenth(value) as f32 } else { f32::NAN };
        visit("lamp", f32::from(u8::from(self.insert)));
        visit("gain_db", round_tenth(self.gain_decibels as f64) as f32);
        visit("in_lufs", reading(has, self.in_lufs));
        visit("out_lufs", reading(has, out));
        visit("off_target_lu", reading(has && self.insert, out - self.target_lufs as f64));
        visit("hold", f32::from(u8::from(self.insert && self.held)));
    }

    /// The meters: IN lamp, the gain (decibels, + lifts), the input's short-term loudness, the output's (input + gain) and
    /// how far it is from TARGET (the face's VU (Volume Unit): 0 = on target), and HOLD (a pause: the gain holds). Why: the face.
    pub fn meters(&self) -> Value {
        let round_tenth = |value: f64| (value * 10.0).round() / 10.0;
        let has = self.in_lufs.is_finite();
        let out = self.in_lufs + self.gain_decibels as f64;
        json!({
            "lamp": self.insert,
            "gain_db": round_tenth(self.gain_decibels as f64),
            "in_lufs": if has { json!(round_tenth(self.in_lufs)) } else { Value::Null },
            "out_lufs": if has { json!(round_tenth(out)) } else { Value::Null },
            "off_target_lu": if has && self.insert { json!(round_tenth(out - self.target_lufs as f64)) } else { Value::Null },
            "hold": self.insert && self.held,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// A speech-like programme, mono: noise shaped to a voice's spectrum (a 300 hertz … 3 kilohertz band), in syllables at
    /// about 4 hertz, words of 1 … 2 seconds, pauses of 0.3 … 0.8 seconds, scaled so its loudness (gated as BS.1770 integrated) is
    /// `target_lufs`. Why: the done-when of #119 needs a talker, with the pauses that must not pump the gain.
    fn speech(target_lufs: f64, seconds: f64, seed: u32) -> Vec<f32> {
        let sample_count = (seconds * RATE as f64) as usize;
        let mut state = seed;
        let mut random = move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f64 / (1u32 << 24) as f64
        };
        // band-pass the noise: a high pass at 300 hertz and a low pass at 3 kilohertz, one pole each, twice
        let (high_pass_pole, low_pass_pole) = ((-2.0 * std::f64::consts::PI * 300.0 / RATE as f64).exp(), (-2.0 * std::f64::consts::PI * 3000.0 / RATE as f64).exp());
        let (mut high_pass, mut previous_input, mut low_pass_1, mut low_pass_2) = (0.0, 0.0, 0.0, 0.0);
        let mut out = Vec::with_capacity(sample_count);
        let (mut left, mut talking) = (0usize, false);
        let mut word_samples = 0usize;
        for _ in 0..sample_count {
            if left == 0 {
                talking = !talking;
                left = ((if talking { 1.0 + random() } else { 0.3 + 0.5 * random() }) * RATE as f64) as usize;
                word_samples = 0;
            }
            left -= 1;
            word_samples += 1;
            let noise = random() * 2.0 - 1.0;
            high_pass = high_pass_pole * (high_pass + noise - previous_input);
            previous_input = noise;
            low_pass_1 = low_pass_pole * low_pass_1 + (1.0 - low_pass_pole) * high_pass;
            low_pass_2 = low_pass_pole * low_pass_2 + (1.0 - low_pass_pole) * low_pass_1;
            let syllable = (std::f64::consts::PI * 4.0 * word_samples as f64 / RATE as f64).sin().abs();
            out.push(if talking { (low_pass_2 * syllable) as f32 } else { 0.0 });
        }
        let now = integrated(&out);
        let gain = 10f64.powf((target_lufs - now) / 20.0) as f32;
        out.iter_mut().for_each(|sample| *sample *= gain);
        out
    }

    /// BS.1770 integrated loudness (−70 LUFS absolute gate, −10 LU relative), 400 milliseconds blocks, 75 % overlap. Why: the
    /// tests' reference meter, so "at −36 LUFS" means what a meter reads.
    fn integrated(samples: &[f32]) -> f64 {
        let mut filters = weighting_filters(RATE as f64);
        let weighted: Vec<f64> = samples.iter().map(|&sample| { let shelved = filters[0].run(sample as f64); filters[1].run(shelved) }).collect();
        let (block_length, hop_length) = (19_200usize, 4_800usize);
        let mut mean_squares = Vec::new();
        let mut start = 0;
        while start + block_length <= weighted.len() {
            mean_squares.push(weighted[start..start + block_length].iter().map(|sample| sample * sample).sum::<f64>() / block_length as f64);
            start += hop_length;
        }
        let above_absolute_gate: Vec<f64> = mean_squares.iter().copied().filter(|&mean_square| lufs(mean_square) > -70.0).collect();
        if above_absolute_gate.is_empty() {
            return f64::NEG_INFINITY;
        }
        let relative_gate = lufs(above_absolute_gate.iter().sum::<f64>() / above_absolute_gate.len() as f64) - 10.0;
        let gated: Vec<f64> = above_absolute_gate.iter().copied().filter(|&mean_square| lufs(mean_square) > relative_gate).collect();
        lufs(gated.iter().sum::<f64>() / gated.len() as f64)
    }

    /// Runs `samples` (mono) through `leveler` in 256-frame blocks, as a host does.
    fn run(leveler: &mut M406L, samples: &mut [f32]) {
        for part in samples.chunks_mut(256) {
            leveler.process(RATE, &mut [part]);
        }
    }

    /// The done-when of #119: a talker at −36 LUFS and one at −16 LUFS both settle to TARGET ± 1 LU within 10 seconds
    /// (the loudness of seconds 10 … 20 of the output, read by a BS.1770 meter).
    #[test]
    fn quiet_and_loud_talkers_settle_to_target_within_10_seconds() {
        // −36 to −18 would need 18 decibels, past `MAX GAIN` (15): the quiet talker is tried at the targets it can reach
        for (talker_lufs, seed, targets) in [(-36.0, 7u32, [-23.0f32, -24.0, -22.0]), (-16.0, 11, [-23.0, -18.0, -24.0])] {
            for target in targets {
                let mut samples = speech(talker_lufs, 20.0, seed);
                assert!((integrated(&samples) - talker_lufs).abs() < 0.05);
                let mut leveler = M406L::new();
                leveler.set(json!({"target_lufs": target}).as_object().unwrap()).unwrap();
                run(&mut leveler, &mut samples);
                let settled = integrated(&samples[10 * RATE as usize..]);
                assert!((settled - target as f64).abs() <= 1.0, "talker at {talker_lufs} LUFS, target {target}: {settled:.2} LUFS after 10 s ({})", leveler.meters());
            }
        }
    }

    /// The done-when of #119: silence holds the gain within 0.5 decibels for 30 seconds (and so does room tone under GATE).
    #[test]
    fn silence_holds_the_gain_for_30_seconds() {
        for floor in [0.0f32, 10f32.powf(-62.0 / 20.0)] {
            let mut leveler = M406L::new();
            let mut samples = speech(-36.0, 12.0, 3);
            run(&mut leveler, &mut samples);
            let gain_before = leveler.meters()["gain_db"].as_f64().unwrap();
            assert!(gain_before > 10.0, "it lifted the quiet talker: {gain_before}");
            let mut seed = 99u32;
            let mut quiet: Vec<f32> = (0..30 * RATE as usize)
                .map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    floor * ((seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0)
                })
                .collect();
            let mut worst = 0f64;
            for part in quiet.chunks_mut(4800) {
                leveler.process(RATE, &mut [part]);
                worst = worst.max((leveler.meters()["gain_db"].as_f64().unwrap() - gain_before).abs());
            }
            assert!(worst <= 0.5, "floor {floor}: the gain moved {worst:.2} dB in the pause");
            assert_eq!(leveler.meters()["hold"], true);
        }
    }

    /// `MAX GAIN` bounds it: a talker at −50 LUFS (just over the gate) gets 15 decibels and no more; with `MAX GAIN` 6, 6.
    #[test]
    fn maximum_gain_bounds_the_lift() {
        for (maximum, wanted) in [(15.0f32, 15.0f64), (6.0, 6.0)] {
            let mut leveler = M406L::new();
            leveler.set(json!({"max_gain_db": maximum, "gate_lufs": -70.0}).as_object().unwrap()).unwrap();
            let mut samples = speech(-45.0, 20.0, 5);
            run(&mut leveler, &mut samples);
            let gain = leveler.meters()["gain_db"].as_f64().unwrap();
            assert!((gain - wanted).abs() < 0.2, "max {maximum}: {gain}");
        }
    }

    /// The gain moves smoothly: on a quiet 1 kilohertz tone it lifts, and the gain (output / input) never steps more than
    /// 0.0001 from one sample to the next (the ramp across each 100 milliseconds block).
    #[test]
    fn the_gain_ramps_without_a_step() {
        let mut leveler = M406L::new();
        let source: Vec<f32> = (0..5 * RATE as usize).map(|sample_index| (0.01 * (2.0 * std::f64::consts::PI * 1000.0 * sample_index as f64 / RATE as f64).sin()) as f32).collect();
        let mut samples = source.clone();
        run(&mut leveler, &mut samples);
        let gains: Vec<f32> = source.iter().zip(&samples).filter(|(input, _)| input.abs() > 0.005).map(|(input, output)| output / input).collect();
        assert!(gains.last().unwrap() > &2.0, "it lifted: {}", gains.last().unwrap());
        let worst = gains.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0f32, f32::max);
        assert!(worst < 2e-3, "{worst}");
    }

    /// IN out: straight through. Wrong settings are refused, and nothing changes.
    #[test]
    fn out_is_straight_through_and_settings_are_checked() {
        let mut leveler = M406L::new();
        leveler.set(json!({"insert": false}).as_object().unwrap()).unwrap();
        let source = speech(-36.0, 2.0, 1);
        let mut samples = source.clone();
        run(&mut leveler, &mut samples);
        assert_eq!(samples, source);
        assert!(leveler.set(json!({"target_lufs": -10.0}).as_object().unwrap()).is_err());
        assert!(leveler.set(json!({"rise_s": 5.0, "fall_s": 0.0}).as_object().unwrap()).is_err());
        assert_eq!(leveler.settings()["rise_s"], 3.0);
        assert!(leveler.set(json!({"ratio": 2}).as_object().unwrap()).is_err());
    }

    /// The K-weighting reads BS.1770's known answer: a 997 hertz sine at −20 decibels relative to full scale on one channel is −23.0 LUFS (±0.1).
    #[test]
    fn weighting_reads_997_hertz_at_minus_20_as_minus_23() {
        let samples: Vec<f32> = (0..RATE as usize * 3).map(|sample_index| (0.1 * (2.0 * std::f64::consts::PI * 997.0 * sample_index as f64 / RATE as f64).sin()) as f32).collect();
        assert!((integrated(&samples) + 23.0).abs() < 0.1, "{}", integrated(&samples));
    }

    /// `read_meters` gives the same names and values as `meters`, before any audio and after a second of it.
    #[test]
    fn read_meters_gives_what_meters_gives() {
        let mut module = M406L::new();
        for round in 0..2 {
            if round == 1 {
                let mut left: Vec<f32> = (0..48_000).map(|sample_index| (sample_index as f32 * 0.13).sin() * 0.5).collect();
                let mut right = left.clone();
                for (left_block, right_block) in left.chunks_mut(256).zip(right.chunks_mut(256)) {
                    module.process(48_000, &mut [left_block, right_block]);
                }
            }
            let expected = module.meters();
            let mut count = 0;
            module.read_meters(&mut |name, value| {
                count += 1;
                let wanted = match &expected[name] {
                    serde_json::Value::Bool(flag) => f32::from(u8::from(*flag)),
                    serde_json::Value::Null => f32::NAN,
                    number => number.as_f64().expect("a meter is a number or a flag") as f32,
                };
                assert!(value == wanted || (value.is_nan() && wanted.is_nan()), "{name}: {value} is not {wanted}");
            });
            assert_eq!(Some(count), expected.as_object().map(|meters| meters.len()));
        }
    }
}
