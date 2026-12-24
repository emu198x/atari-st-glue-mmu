# atari-st-glue-mmu

The Atari ST's GLUE and MMU chips, as a Rust crate you can use on their own.

| Crate | Registry |
|---|---|
| [`emu198x-atari-st-glue-mmu`](https://github.com/emu198x/atari-st-glue-mmu/tree/main/crates/emu198x-atari-st-glue-mmu) | [crates.io](https://crates.io/crates/emu198x-atari-st-glue-mmu) |

Part of [Emu198x](https://emu198x.github.io/), a family of cycle-accurate
retro-computing emulators. The Atari ST uses it. The two chips share one
crate because they share the work of putting a picture on the screen and RAM
on the bus.

## What it models

- **GLUE:** the video timing. It models the 50 Hz and 60 Hz colour and 71 Hz
  monochrome line and frame lengths, sync, the display-enable window, the
  HBL and VBL interrupts, and the timer B input, which follows display enable
  24 cycles late. It reads the frequency and resolution registers only at
  fixed positions in the line, so changing them mid-line opens the borders and
  makes the line lengths that sync scrolling uses. All four wakestates are
  there; `set_wakestate` chooses one.
- **MMU:** the RAM. It models the memory configuration register and its DRAM
  row and column mapping, the video base and counter with one video word
  fetched every four CPU cycles while the display is enabled, and the DMA
  address counter that the floppy and hard-disk DMA chip uses.

`tick()` is one 8 MHz CPU cycle. Between ticks the host reads the display
enable line, takes any video fetch that is due, and takes the HBL and VBL
pulses. The chips own no bus and make no callbacks.

The source describes one GLUE and MMU pair and does not distinguish silicon
revisions. I have not checked whether any revision behaves differently.

## Using it

```rust
use emu198x_atari_st_glue_mmu::GlueMmu;

let mut glue = GlueMmu::new(512 * 1024, 512 * 1024); // two banks of RAM
for _ in 0..512 {
    glue.tick(); // one 50 Hz line
}
assert_eq!(glue.position().0, 1);
```

The [API documentation](https://docs.rs/emu198x-atari-st-glue-mmu) is on
docs.rs.

## How it is checked

The tests are unit tests in
[`src/tests.rs`](https://github.com/emu198x/atari-st-glue-mmu/blob/main/crates/emu198x-atari-st-glue-mmu/src/tests.rs).
They cover the three frame shapes, the video fetch pattern, the counter
reload, the HBL and VBL pulses, the timer B input delay, mid-line frequency
and resolution changes in each wakestate, register read-back,
and the DRAM mapping for matching and mismatched configurations. The test file
carries no header naming a source.

| Area | Checked against |
|---|---|
| Whole crate | The source says its facts come from Atari ST documentation and were cross-checked against Hatari's `video.h`, `video.c` and `stMemory.c`. Individual tests name no source. |
| Mid-line changes and wakestates | "ST STE Scanlines" (AtariForumWiki, collected by Troed of SYNC, 2020): twelve line lengths its authors saw on real STs. The Atari ST machine also runs Troed's WSDETECT (2015), which tells the four wakestates apart on real hardware, and gets its published result for each. |
| When the frame and line lengths are chosen | Atari's schematics for the later combined chip (ST-4081, "ST MCU / GLUE Combo", 1988, sheets 26, 27, 29 and 30), recovered by Christian Zietz |
| DRAM row and column rule | Christian Zietz's reverse-engineering of the MMU, which the source says Hatari also documents |

Hatari is an emulator, not a measurement of hardware. No test here compares
the crate with a recording from a real ST.

## Known accuracy bugs

Every Emu198x chip shares one issue tracker, in the
[emulator's repository](https://github.com/emu198x/emu198x/issues?q=is%3Aissue%20is%3Aopen%20label%3Achip%3Aatari-st-glue-mmu),
where this chip's issues carry the `chip:atari-st-glue-mmu` label. This list was
last checked against it on 10 December 2026.

No accuracy bugs are open against this chip.

## Uncertainties

- **The frame's length.** The schematics above are for the STE's chip. I have
  assumed the ST's separate GLUE also chooses it as the frame starts.
- **Which wakestate is typical.** A real ST starts in any of the four. This
  crate starts in state 3 so that runs repeat.

## Not modelled

- **Blanking and disturbed sync pulses.** A change that cancels or stretches a
  sync pulse upsets a real monitor. Here it only affects the display window.
- **The picture's shift of up to three pixels between wakestates.**
- **Early GLUEs** that start the 50 Hz display 16 lines higher.
- **The STE's version of the tests**, which allows for hardware scrolling.

## Reporting a difference from real hardware

Open an issue on
[emu198x/emu198x](https://github.com/emu198x/emu198x/issues/new/choose),
whether you use this crate on its own or inside the emulator. This
repository takes pull requests but not issues, so that every report is in
one place and nobody has to know which chip is at fault before filing.

The most useful reports name the ST model, its TOS version and the memory configuration, include the program or register
sequence, and say what real hardware does and how you know: a documentation page, a recording, or a test from a suite.

## Contributing

See the [contributing guide](https://github.com/emu198x/.github/blob/main/CONTRIBUTING.md).
A fix should cite the hardware source it follows and come with a test that
fails without it.

## Releases and licence

The crate is versioned on its own and bumps only when it changes; see the
[changelog](https://github.com/emu198x/atari-st-glue-mmu/blob/main/crates/emu198x-atari-st-glue-mmu/CHANGELOG.md).
Releases go through release-plz: merging its release pull request tags the
crate and publishes it.

Licensed GPL-2.0-or-later.
