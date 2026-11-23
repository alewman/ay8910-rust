#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Write register-stream lockstep scripts (rung 2): seeded random and scripted bus sequences
for every part, which both cores run (scripts/lockstep_ref.py, examples/ay8910-trace.rs).

    python3 scripts/lockstep_gen.py OUT_DIR [--count 48] [--seed 1] [--steps 3000]

``--count`` scripts per part (AY8910, AY8912, AY8913, YM2149, SUNSOFT_5B), seeded so a run is
reproducible. Imports nothing from either core.

A script is text, one call per line (numbers decimal):

    variant AY8910 record 1        the constructor: the part and record= (first line)
    mode digest | mode full        hashes, or every level written out (second line)
    s V / d V / w R V              select(V) / write(V) / write_register(R, V)
    r / rr R                       read() / read_register(R)
    pa V / pa -                    the levels the outside drives on port A, or none (pb: B)
    la 1 / la 0                    the board listens to port A's output, or not (lb: B)
    div N                          clock_divider = N (the /SEL pin)
    reset                          reset()
    tick N                         N x (tick(); levels()): the polled path
    run N                          run(N)
    take / samples                 take_outputs() / take_samples()
    mix / levels / state / tables  mix(), levels(), every attribute, every part and table
    save                           a save state round trip on the Rust side (rung 4)

The random part writes every register with any byte and with the values that matter (period
0 and 1, short periods, envelope volumes, the shape), bare address bytes (deselecting ones
too), bare data bytes, reads of every register, the ports' pins and directions, /RESET, and
the /SEL pin on the YM2149; it runs by every length from 0 up, so every event lands on every
phase of the divider (and of the 5B's halving). The scripted parts: envelope restarts on each
of the eight phases under odd and even counts (both halves of the divider), period-0 and
period-1 tones, noise and envelopes, periods shortened while the strobe is open, every mixer
value, and the ports both ways against the outside.
"""

from __future__ import annotations

import argparse
import random
from pathlib import Path

PARTS = ("AY8910", "AY8912", "AY8913", "YM2149", "SUNSOFT_5B")


class Script:
    def __init__(self, rng: random.Random, part: str, record: bool) -> None:
        self.rng = rng
        self.part = part
        self.divider = 2 if part == "SUNSOFT_5B" else 1
        self.lines = [f"variant {part} record {int(record)}", "mode digest"]

    def emit(self, line: str) -> None:
        self.lines.append(line)

    def w(self, register: int, value: int) -> None:
        self.emit(f"w {register} {value & 0xFF}")

    def run(self, clocks: int) -> None:
        self.emit(f"run {clocks}")

    def gap(self) -> None:
        rng = self.rng
        self.run(rng.choice((0, 1, 2, 3, 5, 7, 8, 9, 15, 16, 17, 31, 64, 100, 255, 777)))

    def take(self) -> None:
        self.emit(self.rng.choice(("take", "take", "samples")))

    # ----- the scripted parts --------------------------------------------------------------

    def restarts(self) -> None:
        """The shape written on each of the eight phases (and each of the 5B's two input
        clocks), the envelope's counter left odd or even, at periods 0 to 3."""
        rng = self.rng
        self.w(7, 0x3F)
        self.w(8 + rng.randrange(3), 0x10)
        for period in rng.sample((0, 1, 2, 3), rng.randrange(1, 5)):
            self.w(11, period)
            self.w(12, 0)
            for offset in range(8 * self.divider):
                self.w(13, rng.randrange(16))
                self.run(8 * self.divider * rng.choice((1, 2, 3, 5)) + offset)
                self.w(13, rng.choice((0x08, 0x0A, 0x0C, 0x0E, rng.randrange(16))))
                self.run(rng.choice((40, 130, 300)))
            self.take()

    def period_zero(self) -> None:
        """Tones, noise and envelope at periods 0 and 1, written on every phase."""
        rng = self.rng
        self.w(7, rng.choice((0x38, 0x07, 0x00, 0x30, rng.randrange(64))))
        for channel in range(3):
            self.w(8 + channel, rng.choice((15, 0x10, 9)))
        for offset in range(8 * self.divider):
            for register in (0, 2, 4, 6, 11):
                self.w(register, rng.choice((0, 1)))
            for register in (1, 3, 5, 12):
                self.w(register, 0)
            self.w(13, rng.randrange(16))
            self.run(16 * self.divider * rng.choice((2, 5)) + offset)
        self.take()

    def open_strobe(self) -> None:
        """A long tone period shortened under a running count, on every phase."""
        rng = self.rng
        channel = rng.randrange(3)
        self.w(7, 0x3F & ~(1 << channel))
        self.w(8 + channel, 15)
        for offset in range(8 * self.divider):
            self.w(channel * 2 + 1, 0)
            self.w(channel * 2, 40)
            self.run(8 * self.divider * rng.choice((25, 30, 33)) + offset)
            self.w(channel * 2, rng.choice((0, 1, 5, 7)))
            self.run(8 * self.divider * 12)
        self.take()

    def mixer(self) -> None:
        """Every mixer value over tone, noise and envelope."""
        rng = self.rng
        for register, value in ((0, 3), (2, 5), (4, 11), (6, 2), (11, 3), (12, 0), (13, 0x0E)):
            self.w(register, value)
        for channel in range(3):
            self.w(8 + channel, rng.choice((15, 0x10, 7)))
        for value in range(64):
            self.w(7, value | (rng.randrange(4) << 6))
            self.run(rng.choice((97, 301)))
        self.take()

    def ports(self) -> None:
        """Both ports as inputs and outputs, the outside driving, listened or not."""
        rng = self.rng
        for _ in range(rng.randrange(10, 60)):
            roll = rng.random()
            if roll < 0.15:
                self.emit(f"pa {rng.choice(('-', rng.randrange(256)))}")
            elif roll < 0.3:
                self.emit(f"pb {rng.choice(('-', rng.randrange(256)))}")
            elif roll < 0.38:
                self.emit(f"{rng.choice(('la', 'lb'))} {int(rng.random() < 0.7)}")
            elif roll < 0.55:
                self.w(7, rng.choice((0x00, 0x40, 0x80, 0xC0)) | rng.randrange(64))
            elif roll < 0.7:
                self.w(rng.choice((14, 15)), rng.randrange(256))
            elif roll < 0.85:
                self.emit(f"rr {rng.choice((14, 15, 7, rng.randrange(256)))}")
            else:
                self.emit(f"s {rng.choice((14, 15))}")
                self.emit("r")
            self.run(rng.choice((0, 1, 3, 20)))

    # ----- the random part -----------------------------------------------------------------

    def value_for(self, register: int) -> int:
        rng = self.rng
        if rng.random() < 0.3:
            return rng.randrange(256)
        if register in (1, 3, 5, 12):
            return rng.choice((0, 0, 0, 1, 0x0F, 0xF0))
        if register in (0, 2, 4, 6, 11):
            return rng.choice((0, 1, 2, 3, 5, 8, 12, 31, rng.randrange(256)))
        if register == 7:
            return rng.randrange(256) & rng.randrange(256)
        if register in (8, 9, 10):
            return rng.choice((15, 0x10, 0x1F, 0, rng.randrange(16), rng.randrange(256)))
        return rng.randrange(256)

    def random_step(self) -> None:
        rng = self.rng
        roll = rng.random()
        if roll < 0.34:
            register = rng.randrange(16)
            self.w(register, self.value_for(register))
        elif roll < 0.38:
            self.emit(f"s {rng.choice((rng.randrange(16), rng.randrange(256), 0x10, 0x80, 0xF8))}")
        elif roll < 0.42:
            self.emit(f"d {rng.randrange(256)}")
        elif roll < 0.45:
            self.emit("r")
        elif roll < 0.48:
            self.emit(f"rr {rng.randrange(256)}")
        elif roll < 0.68:
            self.gap()
        elif roll < 0.72:
            self.run(rng.randrange(1000, 20000))
        elif roll < 0.75:
            self.emit(f"tick {rng.randrange(1, 300)}")
        elif roll < 0.83:
            self.take()
        elif roll < 0.85:
            self.emit(rng.choice(("mix", "levels")))
        elif roll < 0.87:
            self.emit("state")
        elif roll < 0.89:
            self.emit("save")
        elif roll < 0.895:
            self.emit("reset")
        elif roll < 0.905 and self.part == "YM2149":
            self.emit(f"div {rng.choice((1, 2))}")
        elif roll < 0.93:
            self.restarts()
        elif roll < 0.945:
            self.period_zero()
        elif roll < 0.96:
            self.open_strobe()
        elif roll < 0.97:
            self.mixer()
        else:
            self.ports()


def script(rng: random.Random, part: str, steps: int, record: bool) -> list[str]:
    s = Script(rng, part, record)
    s.emit("tables")
    s.emit("state")
    s.emit("la 1")
    s.emit("lb 1")
    s.restarts()  # something sounding from the start
    while len(s.lines) < steps:
        s.random_step()
    s.emit("take")
    s.emit("state")
    return s.lines


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("out_dir", type=Path)
    parser.add_argument("--count", type=int, default=48)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--steps", type=int, default=3000)
    args = parser.parse_args()
    args.out_dir.mkdir(parents=True, exist_ok=True)
    for part in PARTS:
        for n in range(args.count):
            rng = random.Random(f"{args.seed}-{part}-{n}")
            lines = script(rng, part, args.steps, record=n % 4 != 3)
            (args.out_dir / f"{part}-{n:03d}.txt").write_text("\n".join(lines) + "\n")
    print(f"{len(PARTS) * args.count} scripts in {args.out_dir}")


if __name__ == "__main__":
    main()
