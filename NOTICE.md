<!-- SPDX-License-Identifier: MIT -->
# Notices

ay8910-rust is MIT (see `LICENSE`), a transcription of ay8910-python (MIT) at `a3bb485`. Like
its reference it holds one table taken from elsewhere, kept under its own notice, and carries
facts its reference read in other sources, credited here. The account is
[docs/provenance.md](docs/provenance.md) and ay8910-python's.

## Taken, with its notice

**ayumi** (Peter Sovietov, https://github.com/true-grue/ayumi at `07c08b4`): the YM2149's
measured DAC levels, `YM_dac_table` in `ayumi.c`, are `DAC_YM_MEASURED` in
`src/variants.rs` (through ay8910-python's `variants.py`), where this notice is also kept:

    The MIT License

    Copyright (c) Peter Sovietov, http://sovietov.com

    Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the "Software"), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in
    all copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
    THE SOFTWARE.

## Facts read, credited

- **MAME** `src/devices/sound/ay8910.cpp` and `ay8910.h` (Couriersud and others;
  `license:BSD-3-Clause` on both files, MAME `518bb5e`): hardware statements in its prose
  ("Tested and confirmed on hardware" register widths; the noise register "verified on
  AY-3-8910 and YM2149 chips"; the read after an address byte; *Kid Niki*'s output-port
  read; "YM2149: no anomaly"). No code or table of it is in this crate, so the files that
  cite these facts stay `MIT`.
- **Matthew Westcott**'s AY-3-8910 voltages (comp.sys.sinclair, 2001; placed in the public
  domain by him, as quoted in MAME's `ay8910.cpp`): `DAC_AY_MEASURED`.
- **rainwarrior** (Brad Smith): the NESdev wiki's Sunsoft 5B hardware verifications, forum
  threads 17741 and 17745, and the `nes-audio-tests` programs, whose streams rung 3 reads
  from the reference's checkout, never committed ("credit appreciated").
- **General Instrument**'s AY-3-8910/8912/8913 data sheet and **Yamaha**'s YM2149 catalog:
  the programmer's model, the pins and the formulas.
- **deathsoft**'s transistor-level schematic of the AY-3-8910 die and **lvd**'s Verilog model
  of it (GPL-3.0) and **nukeykt**'s YM2203-LLE (GPL-2.0-or-later): run as closed boxes only,
  by ay8910-python's validation through the family's GPL tools, never by this crate; nothing
  of them is in this repository.
