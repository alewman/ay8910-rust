// SPDX-License-Identifier: MIT
//! The contract: time, the bus, the generators and the outputs (ay8910-python's
//! docs/contract.md).
//!
//! ay8910-python's `tests/test_chip.py`, transcribed test for test, in the same order and
//! with the same names; a parametrized test is a loop over its cases. These are the chip's
//! rules stated as tests, each one small enough to read. That the rules are the die's is
//! ay8910-python's referee's business; these keep them from drifting, and are part of the
//! gate the seeded faults are run against (scripts/seeded_faults.py).

// The reference asserts facts about its constant parts, and sets a chip's fields after
// building it, as Python does.
#![allow(clippy::assertions_on_constants, clippy::field_reassign_with_default)]

use ay8910_rust::{
    PSGVariant, AY8910, AY8912, AY8913, CLOCKS_PER_STEP, COUNT_PHASE, PSG, STROBE_PHASE,
    SUNSOFT_5B, VARIANTS, YM2149,
};
use std::collections::BTreeSet;

/// A sequence as (value, length) runs.
fn runs(values: &[u8]) -> Vec<(u8, usize)> {
    let mut found: Vec<(u8, usize)> = Vec::new();
    for &value in values {
        match found.last_mut() {
            Some(last) if last.0 == value => last.1 += 1,
            _ => found.push((value, 1)),
        }
    }
    found
}

/// The lengths of the runs, the first and last dropped (Python's `runs(...)[1:-1]`).
fn inner_lengths(values: &[u8]) -> BTreeSet<usize> {
    let found = runs(values);
    let inner = if found.len() >= 2 {
        &found[1..found.len() - 1]
    } else {
        &[][..]
    };
    inner.iter().map(|&(_, length)| length).collect()
}

fn channel_a(chip: &mut PSG, clocks: u64) -> Vec<u8> {
    chip.run(clocks);
    chip.take_outputs().iter().map(|l| l[0]).collect()
}

fn tone_chip(variant: PSGVariant, period: u16, volume: u8) -> PSG {
    let mut chip = PSG::new(variant);
    chip.write_register(7, 0x3E); // tone A alone
    chip.write_register(8, volume);
    chip.write_register(0, (period & 0xFF) as u8);
    chip.write_register(1, (period >> 8) as u8);
    chip
}

fn every<T: Copy>(values: &[T], start: usize, step: usize) -> Vec<T> {
    values.iter().skip(start).step_by(step).copied().collect()
}

// -- time ------------------------------------------------------------------------------

#[test]
fn test_one_output_per_input_clock() {
    let mut chip = PSG::default();
    chip.run(5);
    assert_eq!(chip.take_outputs().len(), 5);
    assert!(chip.take_outputs().is_empty());
    assert_eq!(chip.clock, 5);
}

#[test]
fn test_run_is_tick_that_many_times() {
    let (mut ticked, mut run) = (tone_chip(SUNSOFT_5B, 2, 15), tone_chip(SUNSOFT_5B, 2, 15));
    let mut polled = Vec::new();
    for _ in 0..300 {
        ticked.tick();
        polled.push(ticked.levels());
    }
    run.run(300);
    let from_run = run.take_outputs();
    assert_eq!(polled, from_run);
    assert_eq!(from_run, ticked.take_outputs());
    assert!(ticked.clock == run.clock && run.clock == 300);
}

#[test]
fn test_record_off_queues_nothing() {
    let mut chip = PSG::with_record(AY8910, false);
    chip.run(100);
    assert!(chip.take_outputs().is_empty());
    assert_eq!(chip.clock, 100);
}

#[test]
fn test_silent_after_reset() {
    let mut chip = PSG::default();
    chip.run(1000);
    let set: BTreeSet<[u8; 3]> = chip.take_outputs().into_iter().collect();
    assert_eq!(set, BTreeSet::from([[0, 0, 0]]));
}

#[test]
fn test_the_strobe_then_the_count() {
    assert_eq!((STROBE_PHASE, COUNT_PHASE, CLOCKS_PER_STEP), (2, 3, 8));
}

#[test]
fn test_a_tone_is_high_and_low_for_eight_clocks_a_count() {
    for period in [1u16, 2, 3, 7, 100, 0xFFF] {
        let mut chip = tone_chip(AY8910, period, 15);
        chip.run(8 * period as u64 * 3);
        chip.take_outputs();
        let lengths = inner_lengths(&channel_a(&mut chip, 8 * period as u64 * 6));
        assert_eq!(
            lengths,
            BTreeSet::from([8 * period as usize]),
            "period {period}"
        );
    }
}

#[test]
fn test_tone_period_0_is_period_1() {
    assert_eq!(
        channel_a(&mut tone_chip(AY8910, 0, 15), 400),
        channel_a(&mut tone_chip(AY8910, 1, 15), 400)
    );
}

#[test]
fn test_the_first_edges_after_reset() {
    // The tones are high out of /RESET; held counters cannot expire at the first
    // strobe (clock 2), count on clock 3 and expire on clock 10.
    let mut chip = PSG::default();
    chip.write_register(7, 0x3E);
    chip.write_register(8, 15);
    let mut expected = vec![15u8; 10];
    expected.extend([0; 8]);
    expected.extend([15; 2]);
    assert_eq!(channel_a(&mut chip, 20), expected);
}

#[test]
fn test_a_tone_cannot_be_restarted_by_writing_it() {
    let mut chip = tone_chip(AY8910, 5, 15);
    let plain = channel_a(&mut chip, 600);
    let mut chip = tone_chip(AY8910, 5, 15);
    let mut rewritten = Vec::new();
    for _ in 0..60 {
        chip.write_register(0, 5);
        chip.write_register(1, 0);
        rewritten.extend(channel_a(&mut chip, 10));
    }
    assert_eq!(rewritten, plain);
}

#[test]
fn test_a_shorter_period_ends_the_half_cycle_at_the_next_strobe() {
    let mut chip = tone_chip(AY8910, 40, 15);
    chip.run(8 * 40 * 2 + 4); // just past an edge and the count: phase 4, count 1
    chip.run(8 * 20); // count 21
    chip.take_outputs();
    chip.write_register(0, 5);
    let lengths: Vec<usize> = runs(&channel_a(&mut chip, 100))
        .iter()
        .map(|&(_, l)| l)
        .collect();
    assert_eq!(lengths[..2], [6, 40]);
}

#[test]
fn test_a_period_written_while_the_strobe_is_open_is_compared_at_once() {
    fn edge_after(write_at: u64) -> usize {
        let mut chip = tone_chip(AY8910, 40, 15);
        chip.run(8 * 40 * 2 + 3 + 8 * 20); // phase 3 of the divider, count 21
        chip.take_outputs();
        chip.run(write_at);
        chip.write_register(0, 5);
        chip.run(40 - write_at);
        let out: Vec<u8> = chip.take_outputs().iter().map(|l| l[0]).collect();
        (1..40).find(|&i| out[i] != out[i - 1]).unwrap()
    }

    // Phase 3 is the clock after the strobe's: the strobe is still open and the
    // edge comes with the write itself. A clock later it waits for the next one.
    assert_eq!(edge_after(8), 8);
    assert_eq!(edge_after(9), 15);
}

#[test]
fn test_the_volume_and_the_mixer_act_at_once() {
    let mut chip = PSG::default();
    chip.write_register(7, 0x3F);
    for volume in 0..16 {
        chip.write_register(8, volume);
        assert_eq!(chip.levels(), [volume, 0, 0]);
    }
    chip.write_register(7, 0x3E); // the tone is high out of reset
    chip.write_register(8, 9);
    assert_eq!(chip.levels()[0], 9);
}

// -- the noise -------------------------------------------------------------------------

/// The noise as channel A hears it, one value per shift.
fn noise_bits(period: u8, shifts: u64, variant: PSGVariant) -> Vec<u8> {
    let divider = variant.clock_divider as u64;
    let mut chip = PSG::new(variant);
    chip.write_register(7, 0x37);
    chip.write_register(8, 15);
    chip.write_register(6, period);
    let step = 16 * (period.max(1) as u64) * divider;
    chip.run(step * 4);
    chip.take_outputs();
    chip.run(step * shifts);
    let out: Vec<u8> = chip
        .take_outputs()
        .iter()
        .map(|l| u8::from(l[0] != 0))
        .collect();
    every(&out, step as usize - 1, step as usize)
}

/// A 17-bit register shifting left, fed bit 16 XOR bit 13, started from the
/// single 1 the chip puts into an empty register; heard inverted at bit 16.
fn lfsr(shifts: usize, skip: usize) -> Vec<u8> {
    let (mut register, mut out) = (1u32, Vec::new());
    for index in 0..skip + shifts {
        if index >= skip {
            out.push(((!register >> 16) & 1) as u8);
        }
        register = ((register << 1) | ((register >> 16) ^ (register >> 13)) & 1) & 0x1FFFF;
    }
    out
}

#[test]
fn test_the_noise_is_the_17_bit_register_tapped_at_16_and_13() {
    let heard = noise_bits(1, 400, AY8910);
    assert!((0..40).any(|skip| heard == lfsr(400, skip)));
}

#[test]
fn test_the_noise_steps_every_sixteen_clocks_a_count() {
    for period in [1u8, 2, 5, 31] {
        let mut chip = PSG::default();
        chip.write_register(7, 0x37);
        chip.write_register(8, 15);
        chip.write_register(6, period);
        let p = period as u64;
        chip.run(16 * p * 50);
        chip.take_outputs();
        let lengths = inner_lengths(&channel_a(&mut chip, 16 * p * 300));
        assert!(lengths.iter().all(|length| length % (16 * p as usize) == 0));
        assert!(lengths.contains(&(16 * p as usize)));
    }
}

#[test]
fn test_noise_period_0_is_period_1() {
    assert_eq!(noise_bits(0, 300, AY8910), noise_bits(1, 300, AY8910));
}

#[test]
fn test_the_noise_register_repeats_after_131071_steps() {
    let mut chip = PSG::with_record(AY8910, false);
    chip.noise_register = 1;
    let mut seen = 0u32;
    // Python's loop is unbounded; bounded here so that a broken register fails, not hangs.
    while seen <= 1 << 17 {
        chip.shift_noise();
        seen += 1;
        if chip.noise_register == 1 {
            break;
        }
    }
    assert_eq!(seen, (1 << 17) - 1);
}

#[test]
fn test_an_empty_noise_register_takes_in_a_one() {
    let mut chip = PSG::with_record(AY8910, false);
    assert_eq!(chip.noise_register, 0);
    chip.shift_noise();
    assert_eq!(chip.noise_register, 1);
}

// -- the envelope ----------------------------------------------------------------------

/// The levels a shape steps through, from GI's and Yamaha's shape diagrams:
/// one ramp, then nothing, a held level, or more ramps.
fn shape_levels(shape: u8, top: u8, ramps: usize) -> Vec<u8> {
    let down: Vec<u8> = (0..=top).rev().collect();
    let up: Vec<u8> = (0..=top).collect();
    let mut rising = shape & 4 != 0;
    let mut out = if rising { up.clone() } else { down.clone() };
    for _ in 0..ramps - 1 {
        if shape & 8 == 0 {
            out.extend(vec![0; top as usize + 1]);
        } else if shape & 1 != 0 {
            let level = if rising ^ (shape & 2 != 0) { top } else { 0 };
            out.extend(vec![level; top as usize + 1]);
        } else {
            if shape & 2 != 0 {
                rising = !rising;
            }
            out.extend(if rising { &up } else { &down });
        }
    }
    out
}

/// The envelope's level at each of its steps after a shape write.
fn envelope_levels(variant: PSGVariant, shape: u8, period: u8, steps: usize) -> Vec<u8> {
    let divider = variant.clock_divider as u64;
    let halves = if variant.envelope_steps == 16 { 2 } else { 1 };
    let mut chip = PSG::new(variant);
    chip.write_register(7, 0x3F);
    chip.write_register(8, 0x10);
    chip.write_register(11, period);
    chip.run(8 * 16 * divider); // the start of the divider's eight: the counter is held
    chip.take_outputs();
    chip.write_register(13, shape);
    let step = 8 * (period.max(1) as u64) * halves * divider;
    chip.run(step * steps as u64);
    let out: Vec<u8> = chip.take_outputs().iter().map(|l| l[0]).collect();
    every(&out, step as usize / 2, step as usize)
}

#[test]
fn test_every_envelope_shape() {
    for variant in [AY8910, YM2149, SUNSOFT_5B] {
        for shape in 0..16 {
            let top = variant.envelope_steps - 1;
            let expected = shape_levels(shape, top, 4);
            assert_eq!(
                envelope_levels(variant.clone(), shape, 1, expected.len()),
                expected,
                "{} shape {shape}",
                variant.name
            );
        }
    }
}

#[test]
fn test_an_ay_envelope_steps_every_sixteen_clocks_a_count() {
    for period in [1, 3, 10] {
        assert_eq!(
            envelope_levels(AY8910, 0x08, period, 40),
            shape_levels(0x08, 15, 4)[..40]
        );
    }
}

#[test]
fn test_a_yamaha_envelope_has_twice_the_steps_at_twice_the_rate() {
    for period in [1, 3] {
        let ay = envelope_levels(AY8910, 0x0E, period, 64);
        let ym = envelope_levels(YM2149, 0x0E, period, 128);
        let halved: Vec<u8> = every(&ym, 1, 2).iter().map(|level| level >> 1).collect();
        assert_eq!(halved, ay);
    }
}

#[test]
fn test_envelope_period_0_is_period_1() {
    for variant in [AY8910, YM2149] {
        let zero = envelope_levels(variant.clone(), 0x0A, 0, 100);
        assert_eq!(zero, envelope_levels(variant, 0x0A, 1, 100));
    }
}

#[test]
fn test_writing_the_shape_restarts_the_envelope_whatever_the_value() {
    let mut chip = PSG::default();
    chip.write_register(7, 0x3F);
    chip.write_register(8, 0x10);
    chip.write_register(11, 1);
    chip.write_register(13, 0x08);
    chip.run(16 * 7);
    assert!(chip.levels()[0] < 15);
    chip.write_register(13, 0x08);
    assert_eq!(chip.levels()[0], 15);
}

/// Clocks from a shape write on `phase` of the divider, the period counter
/// odd or even, to the first step.
fn first_step_after_restart(phase: u8, odd_count: bool, period: u8) -> usize {
    let mut chip = PSG::default();
    chip.write_register(7, 0x3F);
    chip.write_register(8, 0x10);
    chip.write_register(11, period);
    chip.write_register(12, 1); // a long period while the counter is set up
    chip.run(8 * 9 + phase as u64);
    assert!(chip.phase == phase && !chip.envelope_held);
    chip.envelope_count = if odd_count { 7 } else { 6 };
    chip.write_register(12, 0);
    chip.take_outputs();
    chip.write_register(13, 0x08);
    let out = channel_a(&mut chip, 8 * (period.max(1) as u64) * 4 + 16);
    out.iter().position(|&level| level == 14).unwrap()
}

#[test]
fn test_a_restart_in_the_first_half_clears_the_counter_and_holds_it() {
    // Cleared and held until the count on phase 3; then 4 counts and a strobe to
    // expire once, and the same again for the step.
    for phase in [0u8, 1, 2, 3] {
        let to_count = ((COUNT_PHASE as i32 - phase as i32).rem_euclid(8)) as usize;
        for odd in [false, true] {
            assert_eq!(
                first_step_after_restart(phase, odd, 4),
                to_count + 8 * 8 - 1
            );
        }
    }
}

#[test]
fn test_a_restart_in_the_second_half_leaves_the_counters_lowest_bit() {
    for phase in [4u8, 5, 6, 7] {
        let to_count = ((COUNT_PHASE as i32 - phase as i32).rem_euclid(8)) as usize;
        let even = first_step_after_restart(phase, false, 4);
        let odd = first_step_after_restart(phase, true, 4);
        assert_eq!(even, to_count + 8 * 8 - 1); // restarted from 0
        assert_eq!(odd, even - 8); // restarted from 1: a count sooner
    }
}

#[test]
fn test_a_counter_restarted_at_0_in_the_second_half_can_expire_at_0() {
    // Period 0: nothing holds the counter, and 0 >= 0 at the very next strobe.
    let late = first_step_after_restart(5, false, 0);
    let early = first_step_after_restart(1, false, 0);
    assert_eq!(late, (STROBE_PHASE as i32 - 5).rem_euclid(8) as usize + 8);
    assert_eq!(early, (STROBE_PHASE as i32 - 1).rem_euclid(8) as usize + 16);
}

// -- the mixer and the codes -----------------------------------------------------------

#[test]
fn test_the_mixer_is_tone_or_disabled_and_noise_or_disabled() {
    for mixer in 0..64u8 {
        let mut chip = PSG::with_record(AY8910, false);
        for channel in 0..3 {
            chip.write_register(8 + channel, 15);
        }
        chip.write_register(7, mixer);
        for tones in 0..8u8 {
            for noise_bit in [0u8, 1] {
                chip.tone_output = [tones & 1, tones >> 1 & 1, tones >> 2 & 1];
                chip.noise_register = if noise_bit != 0 { 0 } else { 0x10000 }; // heard inverted
                chip.write_register(7, mixer);
                for channel in 0..3 {
                    let tone = (tones >> channel & 1) | (mixer >> channel & 1);
                    let noise = noise_bit | (mixer >> (channel + 3) & 1);
                    let expected = if tone != 0 && noise != 0 { 15 } else { 0 };
                    assert_eq!(chip.levels()[channel], expected, "mixer {mixer}");
                }
            }
        }
    }
}

#[test]
fn test_an_ay_drives_its_volume_and_a_yamaha_part_twice_it_and_one() {
    let ay = |v: u8| v;
    let ym = |v: u8| 2 * v + 1;
    for (variant, code) in [(AY8910, &ay as &dyn Fn(u8) -> u8), (YM2149, &ym)] {
        let is_ay = variant == AY8910;
        let mut chip = PSG::new(variant);
        chip.write_register(7, 0x3F);
        for volume in 0..16 {
            chip.write_register(9, volume);
            assert_eq!(
                chip.levels(),
                [if is_ay { 0 } else { 1 }, code(volume), code(0)]
            );
        }
    }
}

#[test]
fn test_volume_bit_4_gives_the_channel_to_the_envelope() {
    let mut chip = PSG::default();
    chip.write_register(7, 0x3F);
    chip.write_register(13, 0x0D); // rising, then held at the top
    chip.write_register(10, 0x13);
    chip.run(16 * 5 + 8);
    assert_eq!(chip.levels(), [0, 0, 5]);
}

fn approx(a: f64, b: f64) -> bool {
    // pytest.approx's default: relative 1e-6, absolute 1e-12.
    (a - b).abs() <= (1e-6 * b.abs()).max(1e-12)
}

#[test]
fn test_mix_adds_the_three_levels_by_the_dac_table() {
    let mut chip = PSG::new(YM2149);
    chip.write_register(7, 0x3F);
    for (channel, volume) in [15u8, 8, 0].into_iter().enumerate() {
        chip.write_register(8 + channel as u8, volume);
    }
    let dac = &YM2149.dac;
    assert!(approx(chip.mix(), dac[31] + dac[17] + dac[1]));
    chip.run(3);
    let mix = chip.mix();
    let samples = chip.take_samples();
    assert_eq!(samples.len(), 3);
    assert!(samples.iter().all(|&s| approx(s, mix)));
}

// -- the clock divider -----------------------------------------------------------------

#[test]
fn test_the_5b_moves_on_every_second_clock() {
    let (mut fast, mut slow) = (tone_chip(YM2149, 3, 15), tone_chip(SUNSOFT_5B, 3, 15));
    let ym = channel_a(&mut fast, 500);
    assert_eq!(every(&channel_a(&mut slow, 1000), 1, 2), ym);
    assert!(SUNSOFT_5B.clock_divider == 2 && !SUNSOFT_5B.has_sel_pin);
}

#[test]
fn test_the_ym2149s_sel_pin_halves_its_clock() {
    assert!(YM2149.has_sel_pin && YM2149.clock_divider == 1);
    let mut chip = tone_chip(YM2149, 2, 15);
    chip.clock_divider = 2;
    chip.run(64 * 3);
    chip.take_outputs();
    assert_eq!(
        inner_lengths(&channel_a(&mut chip, 640)),
        BTreeSet::from([32])
    );
}

// -- the bus ---------------------------------------------------------------------------

#[test]
fn test_an_address_byte_with_high_bits_deselects_the_chip() {
    let mut chip = PSG::default();
    chip.select(0x08);
    chip.write(12);
    chip.select(0x13);
    assert!(!chip.selected);
    chip.write(3);
    assert_eq!(chip.read(), 0xFF);
    assert_eq!(chip.address, 8); // the latch kept its register
    chip.select(0x08);
    assert_eq!(chip.read(), 12);
}

#[test]
fn test_nothing_is_selected_after_reset() {
    let mut chip = PSG::default();
    chip.write(0x55);
    assert_eq!(chip.registers, [0; 16]);
}

#[test]
fn test_what_each_register_reads_back() {
    let widths: [u8; 14] = [
        0xFF, 0x0F, 0xFF, 0x0F, 0xFF, 0x0F, 0x1F, 0xFF, 0x1F, 0x1F, 0x1F, 0xFF, 0xFF, 0x0F,
    ];
    for variant in VARIANTS {
        let wide = variant.codes() == 32;
        let mut chip = PSG::new(variant);
        for (register, &width) in widths.iter().enumerate() {
            let register = register as u8;
            chip.write_register(register, 0xFF);
            chip.select(register);
            assert_eq!(chip.read(), if wide { 0xFF } else { width });
            assert_eq!(
                chip.registers[register as usize],
                if wide { 0xFF } else { width }
            );
        }
    }
}

#[test]
fn test_the_engine_uses_only_a_registers_own_bits() {
    let (mut wide, mut narrow) = (PSG::new(YM2149), PSG::new(YM2149));
    for (register, value) in [(7, 0x00), (8, 0x0F), (9, 0x10), (0, 3), (6, 2), (11, 2)] {
        wide.write_register(register, value);
        narrow.write_register(register, value);
    }
    for (register, extra, value) in [
        (1, 0xF0, 0),
        (6, 0xE0, 2),
        (8, 0xE0, 0x0F),
        (13, 0xF0, 0x0A),
    ] {
        wide.write_register(register, extra | value);
        narrow.write_register(register, value);
    }
    wide.run(2000);
    narrow.run(2000);
    assert_eq!(wide.take_outputs(), narrow.take_outputs());
}

#[test]
fn test_an_ays_missing_bits_read_as_the_internal_bus_was_left() {
    let mut chip = PSG::new(AY8910);
    chip.select(1);
    chip.write(0xB7);
    assert_eq!(chip.read(), 0xB7); // the bus still holds the byte written
    chip.select(1);
    assert_eq!(chip.read(), 0x07); // an address byte clears it
    assert_eq!(chip.read_register(1), 0x07);
}

#[test]
fn test_read_register_leaves_the_latch_alone() {
    let mut chip = PSG::default();
    chip.write_register(0, 0x12);
    chip.select(2);
    assert_eq!(chip.read_register(0), 0x12);
    assert_eq!(chip.address, 2);
}

// -- the ports -------------------------------------------------------------------------

#[test]
fn test_an_input_port_reads_the_outside_and_pull_ups_without_one() {
    let mut chip = PSG::default();
    assert_eq!(chip.read_register(14), 0xFF);
    chip.port_a_in = Some(0x5A);
    chip.port_b_in = Some(0xC3);
    assert_eq!(
        (chip.read_register(14), chip.read_register(15)),
        (0x5A, 0xC3)
    );
}

/// Python's `driven` dict, from the queue: each port's last value told.
fn told(chip: &mut PSG, driven: &mut std::collections::BTreeMap<&'static str, u8>) {
    for (register, value) in chip.take_port_changes() {
        driven.insert(if register == 14 { "a" } else { "b" }, value);
    }
}

#[test]
fn test_an_output_port_drives_its_latch_and_reads_its_pins() {
    use std::collections::BTreeMap;
    let mut driven = BTreeMap::new();
    let mut chip = PSG::default();
    chip.port_a_out = true;
    chip.port_b_out = true;
    chip.write_register(14, 0x12);
    told(&mut chip, &mut driven);
    assert!(driven.is_empty()); // an input drives nothing new
    chip.write_register(7, 0x40);
    told(&mut chip, &mut driven);
    assert_eq!(driven, BTreeMap::from([("a", 0x12)])); // told of a change, and only of a change
    chip.write_register(14, 0x34);
    chip.write_register(15, 0x56);
    chip.write_register(7, 0xC0);
    told(&mut chip, &mut driven);
    assert_eq!(driven, BTreeMap::from([("a", 0x34), ("b", 0x56)]));
    assert_eq!(chip.read_register(14), 0x34);
    chip.port_a_in = Some(0xF0); // the outside pulls four pins low
    assert_eq!(chip.read_register(14), 0x30);
    chip.write_register(7, 0x00);
    told(&mut chip, &mut driven);
    assert_eq!(driven, BTreeMap::from([("a", 0xFF), ("b", 0xFF)]));
}

#[test]
fn test_a_port_that_is_not_bonded_out_sees_only_its_pull_ups() {
    for (variant, bonded) in [(AY8912, "A"), (AY8913, ""), (SUNSOFT_5B, "")] {
        let mut chip = PSG::new(variant);
        chip.port_a_in = Some(0x00);
        chip.port_b_in = Some(0x00);
        chip.port_a_out = true;
        chip.port_b_out = true;
        let has_a = bonded.contains('A');
        assert_eq!(chip.read_register(14), if has_a { 0x00 } else { 0xFF });
        assert_eq!(chip.read_register(15), 0xFF);
        chip.write_register(15, 0x21);
        chip.write_register(7, 0x80);
        assert_eq!(chip.read_register(15), 0x21); // the latch is there all the same
        chip.write_register(14, 0x43);
        chip.write_register(7, 0xC0);
        let called: Vec<u8> = chip.take_port_changes().iter().map(|&(_, v)| v).collect();
        assert_eq!(called, if has_a { vec![0x43] } else { vec![] });
    }
}

// -- reset -----------------------------------------------------------------------------

#[test]
fn test_reset_is_power_on() {
    let mut chip = tone_chip(AY8910, 3, 15);
    chip.write_register(13, 0x0E);
    chip.write_register(6, 4);
    chip.run(12345);
    chip.reset();
    let mut fresh = PSG::default();
    assert!(chip.clock == 0 && chip.take_outputs().is_empty());
    for used in [&mut chip, &mut fresh] {
        used.write_register(7, 0x00);
        for register in [8, 9, 10] {
            used.write_register(register, if register == 9 { 0x10 } else { 15 });
        }
    }
    chip.run(5000);
    fresh.run(5000);
    assert_eq!(chip.take_outputs(), fresh.take_outputs());
}
