//! Atari ST GLUE and MMU.
//!
//! Two of the ST's custom chips share the work of putting a picture on the
//! screen and RAM on the bus:
//!
//! - **GLUE** generates the video timing: the line and frame lengths, the sync
//!   pulses, the display-enable window, and the HBL and VBL interrupts.
//! - **MMU** owns the RAM. It decodes the memory configuration register
//!   (`$FF8001`) into DRAM row and column addresses, holds the video base and
//!   counter (`$FF8201`–`$FF8209`) and fetches one video word every four CPU
//!   cycles while the display is enabled. It also holds the DMA address
//!   counter (`$FF8609`–`$FF860D`) the floppy and hard-disk DMA chip uses.
//!
//! [`GlueMmu::tick`] is one CPU cycle (8 MHz). After each tick the host reads
//! the display-enable line ([`GlueMmu::display_enable`]), takes the video
//! fetch address if one is due ([`GlueMmu::take_fetch`]), and the HBL and VBL
//! pulses ([`GlueMmu::take_hbl`], [`GlueMmu::take_vbl`]). The timer B input
//! ([`GlueMmu::timer_b_input`]) is display enable as the MFP sees it.
//!
//! # Timing
//!
//! | Mode | Cycles per line | Lines per frame | DE cycles | DE lines |
//! |---|---|---|---|---|
//! | 50 Hz colour | 512 | 313 | 56–375 | 63–262 |
//! | 60 Hz colour | 508 | 263 | 52–371 | 34–233 |
//! | 71 Hz mono | 224 | 501 | 4–163 | 34–433 |
//!
//! The HBL pulse comes 4 cycles before the end of every line and the VBL
//! pulse at cycle 60 of line 0. "ST STE Scanlines" (AtariForumWiki) says each
//! interrupt follows the end of its sync pulse but gives no cycle for it, so
//! both come from programs that lock themselves to the display, run with the
//! 68000's E clock wait modelled:
//!
//! - HBL: *Just Buggin'* (Alien Cracking Formation, 1992) needs it no more
//!   than 4 cycles before the line starts, and *Cuddly Demos* (The Carebears,
//!   1989) needs it at least 1 cycle before.
//! - VBL: *Mindbomb* (The Lost Boys, 1990) starts from every power-on time
//!   tried with it at 60 to 62, and from only some with it earlier or later.
//!
//! Vertical sync starts three lines before the end of the frame. It ends the
//! display at cycle 22 if a program has opened the bottom border ("ST STE
//! Scanlines", AtariForumWiki), and the video counter reloads from the base at
//! cycle 56 of the same line. The timer B input follows display enable 24 cycles
//! late, so the MFP's event counter counts the end of each displayed line where
//! hardware sees it.
//!
//! # Changing frequency or resolution mid-line
//!
//! The GLUE does not follow a fixed window. It compares its counters with a
//! position for each frequency, and tests the sync register (`$FF820A`) and
//! resolution register (`$FF8260`) only at those positions. A program that
//! changes them around a test makes the GLUE miss it, or pass one meant for
//! another frequency. That opens the borders and makes the odd line lengths
//! that sync scrolling is built from.
//!
//! | Position | If | Then |
//! |---|---|---|
//! | 4 | 71 Hz | display on |
//! | 52 | 60 Hz | display on |
//! | 54 | | the line's length: 508 at 60 Hz, 512 at 50 Hz, 224 at 71 Hz |
//! | 56 | 50 Hz | display on |
//! | 164 | 71 Hz | display off |
//! | 372 | 60 Hz | display off |
//! | 376 | 50 Hz | display off |
//! | length − 50 | not 71 Hz | horizontal sync: display off |
//! | length − 10 | | the vertical window, for the next line |
//!
//! These are the positions of "ST STE Scanlines" (AtariForumWiki, collected by
//! Troed of SYNC, 2020), which counts from 8 cycles before cycle 0 here. The
//! vertical window opens and closes at each frequency's own lines, tested the
//! same way. The frame's length is chosen once, as the frame starts: Atari's
//! schematics for the later combined chip (ST-4081, "ST MCU / GLUE Combo",
//! 1988, sheets 26, 27, 29 and 30) load it into the vertical counter there.
//!
//! How late a write may come and still count depends on [`Wakestate`].
//!
//! # DRAM mapping
//!
//! The configuration register gives each of the two banks a size of 128 KB,
//! 512 KB or 2 MB (bits 3–2 bank 0, bits 1–0 bank 1). The MMU always drives
//! ten multiplexed address lines: the row is CPU address bits 1–10, and the
//! column starts at bit 9, 10 or 11 for the configured size. A DRAM chip of
//! 64, 256 or 1024 kbit latches only the low 8, 9 or 10 lines of each.
//! [`GlueMmu::translate`] applies that rule, so a configuration larger than
//! the fitted chips aliases RAM exactly the way TOS's memory test expects.
//!
//! # Not modelled
//!
//! - Blanking, and the sync pulses' own shape. A change that cancels or
//!   stretches a sync pulse disturbs a real monitor; here it only has its
//!   effect on the display window.
//! - The picture's shift of up to three pixels between wakestates.
//! - Early GLUEs that start the 50 Hz display 16 lines higher.
//! - The STE's version of these tests, which allows for hardware scrolling.
//!
//! # Reference
//!
//! Atari ST documentation: Atari ST Internals (Gerits, Englisch and Bruckmann; Abacus Software, 1988), The Atari Compendium (Scott D. Sanders, Software Development Systems, 1992) and Atari Profibuch ST-STE-TT (SYBEX-Verlag). Facts
//! cross-checked against Hatari's `video.h`, `video.c` and `stMemory.c`
//! (GPL-2, not used as a code source). The DRAM row/column rule is Christian
//! Zietz's reverse-engineering of the MMU, which Hatari also documents.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// The video timing a line runs at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Frequency {
    Hz50,
    Hz60,
    Hz71,
}

impl Frequency {
    #[must_use]
    pub fn cycles_per_line(self) -> u16 {
        match self {
            Self::Hz50 => 512,
            Self::Hz60 => 508,
            Self::Hz71 => 224,
        }
    }

    #[must_use]
    pub fn lines_per_frame(self) -> u16 {
        match self {
            Self::Hz50 => 313,
            Self::Hz60 => 263,
            Self::Hz71 => 501,
        }
    }

    /// The display-enable window: first cycle, end cycle, first line, end
    /// line.
    #[must_use]
    pub fn display_window(self) -> (u16, u16, u16, u16) {
        match self {
            Self::Hz50 => (56, 376, 63, 263),
            Self::Hz60 => (52, 372, 34, 234),
            Self::Hz71 => (4, 164, 34, 434),
        }
    }
}

/// How the GLUE's clock happened to line up with the MMU's at power-on. The two
/// divide the same clock independently, so an ST starts in any of four states
/// and stays there until it is switched off.
///
/// The state decides how late a register write still counts at a test. The
/// numbers are the scene's, from "ST STE Scanlines" (AtariForumWiki). Programs
/// that place writes on four-cycle boundaries behave alike in most of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wakestate {
    /// The earliest: sync and resolution writes by the test's position.
    One,
    /// The latest: sync writes 2 cycles after it, resolution writes 4.
    Two,
    /// Sync writes by the test's position, resolution writes 2 cycles after.
    #[default]
    Three,
    /// Sync and resolution writes 2 cycles after the test's position.
    Four,
}

impl Wakestate {
    /// How long before the GLUE acts on a test it reads the sync and
    /// resolution registers, in cycles.
    fn latencies(self) -> (u32, u32) {
        match self {
            Self::One => (4, 4),
            Self::Two => (2, 0),
            Self::Three => (4, 2),
            Self::Four => (2, 2),
        }
    }
}

/// Where the GLUE has got to in deciding a line and a frame. Opaque: a host
/// that saves the machine keeps it with [`GlueMmu::raster_state`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RasterState {
    wakestate: Wakestate,
    /// The sync register's 50 Hz bit over the last cycles, newest in bit 0.
    hz50: u8,
    /// The resolution register's high-resolution bit, likewise.
    mono: u8,
    /// The horizontal window over the last cycles, newest in bit 0.
    horizontal: u8,
    vertical: bool,
    line_cycles: u16,
    frame: Frequency,
}

impl RasterState {
    /// The frequency the GLUE sees selected at a test.
    fn selected(&self) -> Frequency {
        let (sync, resolution) = self.wakestate.latencies();
        if self.mono >> resolution & 1 != 0 {
            Frequency::Hz71
        } else if self.hz50 >> sync & 1 != 0 {
            Frequency::Hz50
        } else {
            Frequency::Hz60
        }
    }
}

/// Where in the line the GLUE chooses its length.
const LINE_LENGTH_POSITION: u16 = 54;
/// How long before the end of a line horizontal sync starts.
const HSYNC_LEAD: u16 = 50;
/// How long before the end of a line the vertical window is tested.
const VERTICAL_LEAD: u16 = 10;
/// Cycles from a test to display enable following it.
const WINDOW_DELAY: u16 = 4;
/// How long before the end of a line the HBL pulse comes.
const HBL_LEAD: u16 = 4;
const VBL_CYCLE: u16 = 60;
const COUNTER_RELOAD_CYCLE: u16 = 56;
/// Cycle of the third-last line at which vertical sync ends the display.
const VSYNC_CYCLE: u16 = 22;
const TIMER_B_DELAY: u16 = 24;
/// Every position in a line at which the GLUE could test or change anything,
/// whichever timing is selected.
const TEST_POSITIONS: [u16; 19] = [
    4, 26, 52, 54, 56, 60, 64, 164, 174, 214, 224, 372, 376, 458, 462, 498, 502, 508, 512,
];
/// Every position in a line at which display enable could change, whichever
/// timing is selected: the windows' ends, horizontal sync, the vertical window's
/// test and the cycles that close it.
const WINDOW_POSITIONS: [u16; 13] = [4, 26, 52, 56, 164, 174, 214, 372, 376, 458, 462, 498, 502];

/// A bank size in bytes for a two-bit configuration field.
fn bank_size(field: u8) -> u32 {
    match field & 3 {
        0 => 128 * 1024,
        1 => 512 * 1024,
        _ => 2048 * 1024,
    }
}

/// Address bits per row or column for a bank size.
fn bank_bits(size: u32) -> u32 {
    match size {
        0..=0x2_0000 => 8,
        0x2_0001..=0x8_0000 => 9,
        _ => 10,
    }
}

/// The ST GLUE and MMU.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GlueMmu {
    /// Physical RAM fitted in each bank, in bytes: 0, 128 KB, 512 KB or 2 MB.
    physical: [u32; 2],
    config: u8,
    sync: u8,
    /// The resolution register as the GLUE sees it (2 = 71 Hz monitor).
    resolution: u8,
    video_base: u32,
    video_counter: u32,
    dma_address: u32,

    frequency: Frequency,
    line: u16,
    cycle: u16,
    display_enable: bool,
    /// Display enable over the last [`TIMER_B_DELAY`] cycles, newest in bit 0.
    de_history: u32,
    fetch: Option<u32>,
    hbl: bool,
    vbl: bool,
    frames: u64,
    /// `None` until the first cycle, or after restoring a state saved without
    /// it: the registers are then taken to have held their values all line.
    #[serde(skip)]
    raster: Option<RasterState>,
}

impl GlueMmu {
    /// A GLUE and MMU with `bank0` and `bank1` bytes of RAM fitted (0, 128
    /// KB, 512 KB or 2 MB each).
    #[must_use]
    pub fn new(bank0: u32, bank1: u32) -> Self {
        Self {
            physical: [bank0, bank1],
            config: 0,
            sync: 0x02,
            resolution: 0,
            video_base: 0,
            video_counter: 0,
            dma_address: 0,
            frequency: Frequency::Hz50,
            line: 0,
            cycle: 0,
            display_enable: false,
            de_history: 0,
            fetch: None,
            hbl: false,
            vbl: false,
            frames: 0,
            raster: None,
        }
    }

    /// Physical RAM fitted in bank order, independent of guest configuration.
    #[must_use]
    pub fn physical_banks(&self) -> [u32; 2] {
        self.physical
    }

    /// Bytes of RAM fitted across both banks.
    #[must_use]
    pub fn physical_ram(&self) -> usize {
        (self.physical[0] + self.physical[1]) as usize
    }

    /// The memory configuration value matching the fitted RAM, the value TOS
    /// arrives at after its memory test.
    #[must_use]
    pub fn matching_config(&self) -> u8 {
        let field = |size: u32| match size {
            0..=0x2_0000 => 0,
            0x2_0001..=0x8_0000 => 1,
            _ => 2,
        };
        field(self.physical[0]) << 2 | field(self.physical[1])
    }

    // ---- Timing ----

    /// One CPU cycle.
    pub fn tick(&mut self) {
        // A fetch is this cycle's or nobody's.
        self.fetch = None;
        let mut raster = self.raster.take().unwrap_or_else(|| self.steady_raster());
        raster.hz50 = raster.hz50 << 1 | (self.sync >> 1 & 1);
        raster.mono = raster.mono << 1 | (self.resolution >> 1 & 1);
        let selected = raster.selected();

        if self.cycle == 0 && self.line == 0 {
            raster.frame = selected;
            raster.vertical = false;
        }
        if self.cycle == raster.line_cycles - HBL_LEAD {
            self.hbl = true;
        }
        if self.line == 0 && self.cycle == VBL_CYCLE {
            self.vbl = true;
        }
        let lines = raster.frame.lines_per_frame();
        if self.line == lines - 3 {
            if self.cycle == VSYNC_CYCLE {
                raster.vertical = false;
            }
            if self.cycle == COUNTER_RELOAD_CYCLE {
                self.video_counter = self.video_base;
            }
        }

        let position = self.cycle + WINDOW_DELAY;
        if position == LINE_LENGTH_POSITION {
            self.frequency = selected;
            raster.line_cycles = selected.cycles_per_line();
        }
        let mut horizontal = raster.horizontal & 1 != 0;
        let (on, off, first_line, end_line) = selected.display_window();
        if position == on {
            horizontal = true;
        }
        if position == off
            || (position == raster.line_cycles - HSYNC_LEAD && selected != Frequency::Hz71)
        {
            horizontal = false;
        }
        if position == raster.line_cycles - VERTICAL_LEAD {
            if self.line + 1 == first_line {
                raster.vertical = true;
            } else if self.line + 1 == end_line {
                raster.vertical = false;
            }
        }
        raster.horizontal = raster.horizontal << 1 | u8::from(horizontal);
        self.display_enable = raster.vertical && raster.horizontal >> WINDOW_DELAY & 1 != 0;
        if self.display_enable && self.cycle.is_multiple_of(4) {
            self.fetch = Some(self.video_counter);
            self.video_counter = (self.video_counter + 2) & 0x3F_FFFE;
        }
        self.de_history = self.de_history << 1 | u32::from(self.display_enable);

        self.cycle += 1;
        if self.cycle >= raster.line_cycles {
            self.cycle = 0;
            self.line += 1;
            if self.line >= lines {
                self.line = 0;
                self.frames += 1;
            }
        }
        self.raster = Some(raster);
    }

    /// How many cycles can pass before one could bring an HBL or VBL pulse or
    /// the end of a line, if the host writes no register. With `timer_b`, also
    /// before [`Self::timer_b_input`] could change.
    #[must_use]
    pub fn quiet_cycles(&self, timer_b: bool) -> u32 {
        let Some(raster) = &self.raster else {
            return 0;
        };
        let cycle = self.cycle;
        // Until the GLUE chooses this line's length, it has the last one's.
        let mut end = if cycle + WINDOW_DELAY <= LINE_LENGTH_POSITION {
            LINE_LENGTH_POSITION - WINDOW_DELAY + 1
        } else if cycle <= raster.line_cycles - HBL_LEAD {
            raster.line_cycles - HBL_LEAD
        } else {
            raster.line_cycles
        };
        if self.line == 0 && cycle <= VBL_CYCLE {
            end = end.min(VBL_CYCLE);
        }
        let quiet = u32::from(end - cycle);
        if !timer_b {
            return quiet;
        }
        // The input is display enable as it was, so its next changes are
        // already in the history. Bit `TIMER_B_DELAY` is the input now.
        let recent = self.de_history << (31 - TIMER_B_DELAY);
        let steady = if recent >> 31 != 0 {
            recent.leading_ones()
        } else {
            recent.leading_zeros()
        };
        if steady <= u32::from(TIMER_B_DELAY) {
            return quiet.min(steady - 1);
        }
        if raster.horizontal != 0 && raster.horizontal != 0xFF {
            // The window has just moved, and display enable is about to.
            return quiet.min(u32::from(TIMER_B_DELAY));
        }
        let position = cycle + WINDOW_DELAY;
        let next = WINDOW_POSITIONS
            .into_iter()
            .find(|&at| at >= position)
            .map_or(quiet, |at| u32::from(at - position));
        quiet.min(next + u32::from(TIMER_B_DELAY))
    }

    /// How many cycles can pass before the GLUE next tests anything, if the host
    /// writes no register: display enable holds still, and nothing but the
    /// counters moves. It may be fewer than it could be, never more.
    #[must_use]
    pub fn steady_cycles(&self) -> u32 {
        let settled = |bits: u8, now: u8| bits == if now & 1 != 0 { 0xFF } else { 0 };
        let Some(raster) = &self.raster else {
            return 0;
        };
        if !settled(raster.hz50, self.sync >> 1)
            || !settled(raster.mono, self.resolution >> 1)
            || !settled(raster.horizontal, raster.horizontal)
        {
            return 0;
        }
        let position = self.cycle + WINDOW_DELAY;
        if position > raster.line_cycles {
            // The last cycles of a line, after its HBL.
            return 0;
        }
        TEST_POSITIONS
            .into_iter()
            .find(|&at| at >= position)
            .map_or(0, |at| u32::from(at - position))
    }

    /// Advance `cycles`, no more than [`Self::steady_cycles`], exactly as that
    /// many calls to [`Self::tick`] would, but without offering the video words
    /// to [`Self::take_fetch`]. The first is at the counter's address before the
    /// call, and one is due in each cycle divisible by four while display enable
    /// is on.
    pub fn run_steady(&mut self, cycles: u32) {
        debug_assert!(cycles <= self.steady_cycles());
        if cycles == 0 {
            return;
        }
        let start = u32::from(self.cycle);
        self.cycle += cycles as u16;
        let shift = |bits: u32| bits.checked_shl(cycles).unwrap_or(0);
        self.de_history = if self.display_enable {
            shift(self.de_history) | !shift(!0)
        } else {
            shift(self.de_history)
        };
        self.fetch = None;
        if self.display_enable {
            let end = start + cycles;
            let words = end.div_ceil(4) - start.div_ceil(4);
            // The last cycle's word is still on offer, as it is after a tick.
            if (end - 1).is_multiple_of(4) {
                self.fetch = Some((self.video_counter + 2 * (words - 1)) & 0x3F_FFFE);
            }
            self.video_counter = (self.video_counter + 2 * words) & 0x3F_FFFE;
        }
    }

    /// The address of the next word the MMU will fetch for the display.
    #[must_use]
    pub fn video_counter(&self) -> u32 {
        self.video_counter
    }

    /// Whether the MMU could fetch the byte at `address` for the display in the
    /// next `cycles` cycles, if the host writes no register. It may answer true
    /// for one it would not fetch, never the reverse.
    #[must_use]
    pub fn may_fetch(&self, address: u32, cycles: u32) -> bool {
        // Each logical address has its own byte only when the MMU is set up for
        // the RAM fitted, and the counter is loaded afresh once a frame.
        let reloads = self.line + 3 >= self.frame_frequency().lines_per_frame();
        reloads
            || self.config != self.matching_config()
            || address.wrapping_sub(self.video_counter) & 0x3F_FFFF < (cycles / 4 + 1) * 2
    }

    /// The state after `self.cycle` cycles of a line on which nothing changed.
    fn steady_raster(&self) -> RasterState {
        let frequency = self.frequency;
        let (on, off, first_line, end_line) = frequency.display_window();
        // Bit `n` is the window `n` cycles before the last one ticked.
        let horizontal = (0..8).fold(0, |bits, age| {
            let position = (self.cycle + WINDOW_DELAY).checked_sub(age + 1);
            let open = position.is_some_and(|position| (on..off).contains(&position));
            bits | u8::from(open) << age
        });
        let decided = self.cycle + WINDOW_DELAY > frequency.cycles_per_line() - VERTICAL_LEAD;
        let line = self.line + u16::from(decided);
        RasterState {
            wakestate: Wakestate::default(),
            hz50: if self.sync & 2 != 0 { 0xFF } else { 0 },
            mono: if self.resolution & 2 != 0 { 0xFF } else { 0 },
            horizontal,
            vertical: (first_line..end_line).contains(&line),
            line_cycles: frequency.cycles_per_line(),
            frame: frequency,
        }
    }

    /// What a saved state needs beyond the serialised chip, or `None` when
    /// nothing has changed lately and the rest of the chip implies it.
    #[must_use]
    pub fn raster_state(&self) -> Option<&RasterState> {
        self.raster
            .as_ref()
            .filter(|raster| **raster != self.steady_raster())
    }

    /// Put back what [`Self::raster_state`] gave when the chip was saved.
    pub fn set_raster_state(&mut self, raster: Option<RasterState>) {
        self.raster = raster;
    }

    /// Choose how the GLUE and MMU lined up at power-on.
    pub fn set_wakestate(&mut self, wakestate: Wakestate) {
        let mut raster = self.raster.take().unwrap_or_else(|| self.steady_raster());
        raster.wakestate = wakestate;
        self.raster = Some(raster);
    }

    /// The display-enable line for the cycle just ticked.
    #[must_use]
    pub fn display_enable(&self) -> bool {
        self.display_enable
    }

    /// Display enable as the MFP's timer B input sees it.
    #[must_use]
    pub fn timer_b_input(&self) -> bool {
        self.de_history >> TIMER_B_DELAY & 1 != 0
    }

    /// The video word the MMU fetched this cycle, if any.
    pub fn take_fetch(&mut self) -> Option<u32> {
        self.fetch.take()
    }

    /// The HBL pulse, once per line.
    pub fn take_hbl(&mut self) -> bool {
        std::mem::take(&mut self.hbl)
    }

    /// The VBL pulse, once per frame.
    pub fn take_vbl(&mut self) -> bool {
        std::mem::take(&mut self.vbl)
    }

    /// The timing the whole frame runs at: its number of lines, chosen as it
    /// started.
    #[must_use]
    pub fn frame_frequency(&self) -> Frequency {
        self.raster
            .as_ref()
            .map_or(self.frequency, |raster| raster.frame)
    }

    /// The timing that set the length of this line, or of the last one until
    /// this one's is chosen.
    #[must_use]
    pub fn frequency(&self) -> Frequency {
        self.frequency
    }

    /// The line and cycle within the frame.
    #[must_use]
    pub fn position(&self) -> (u16, u16) {
        (self.line, self.cycle)
    }

    /// Frames completed since power-on.
    #[must_use]
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// Set the resolution as the GLUE sees it, from a `$FF8260` write.
    pub fn set_resolution(&mut self, value: u8) {
        self.resolution = value & 3;
    }

    // ---- Registers ----

    /// Read a byte of the GLUE/MMU's registers at `$FF8000 + offset`.
    /// `None` for an offset these chips do not answer.
    #[must_use]
    pub fn read(&self, offset: u16) -> Option<u8> {
        Some(match offset {
            0x001 => self.config,
            0x201 => (self.video_base >> 16) as u8,
            0x203 => (self.video_base >> 8) as u8,
            0x205 => (self.video_counter >> 16) as u8,
            0x207 => (self.video_counter >> 8) as u8,
            0x209 => self.video_counter as u8,
            0x20A => self.sync | 0xFC,
            0x609 => (self.dma_address >> 16) as u8,
            0x60B => (self.dma_address >> 8) as u8,
            0x60D => self.dma_address as u8,
            _ => return None,
        })
    }

    /// Write a byte at `$FF8000 + offset`. Returns false for an offset these
    /// chips do not answer.
    pub fn write(&mut self, offset: u16, value: u8) -> bool {
        let set = |reg: &mut u32, shift: u32, value: u8| {
            *reg = (*reg & !(0xFF << shift)) | u32::from(value) << shift;
        };
        match offset {
            0x001 => self.config = value & 0x0F,
            0x201 => set(&mut self.video_base, 16, value & 0x3F),
            0x203 => set(&mut self.video_base, 8, value),
            // The STF's counter is read-only; its writes go nowhere.
            0x205 | 0x207 | 0x209 => {}
            0x20A => self.sync = value & 0x03,
            0x609 => set(&mut self.dma_address, 16, value & 0x3F),
            0x60B => set(&mut self.dma_address, 8, value),
            0x60D => set(&mut self.dma_address, 0, value & 0xFE),
            _ => return false,
        }
        true
    }

    /// The video base address.
    #[must_use]
    pub fn video_base(&self) -> u32 {
        self.video_base
    }

    /// The memory configuration register.
    #[must_use]
    pub fn config(&self) -> u8 {
        self.config
    }

    /// Set the memory configuration register directly, as a snapshot or a
    /// warm start does.
    pub fn set_config(&mut self, config: u8) {
        self.config = config & 0x0F;
    }

    /// The DMA address counter.
    #[must_use]
    pub fn dma_address(&self) -> u32 {
        self.dma_address
    }

    /// Advance the DMA counter after a transfer of `bytes`.
    pub fn advance_dma(&mut self, bytes: u32) {
        self.dma_address = (self.dma_address + bytes) & 0x3F_FFFE;
    }

    // ---- RAM ----

    /// The physical RAM offset the MMU drives for logical address `address`,
    /// or `None` if no RAM answers there.
    #[must_use]
    pub fn translate(&self, address: u32) -> Option<usize> {
        let address = address & 0x3F_FFFF;
        let logical = [bank_size(self.config >> 2), bank_size(self.config)];
        let (bank, offset) = if address < logical[0] {
            (0, address)
        } else if address < logical[0] + logical[1] {
            (1, address - logical[0])
        } else {
            return None;
        };
        let physical = self.physical[bank];
        if physical == 0 {
            return None;
        }
        let configured = bank_bits(logical[bank]);
        let fitted = bank_bits(physical);
        let word = offset >> 1;
        let row = word & 0x3FF;
        let column = word >> configured & 0x3FF;
        let mask = (1 << fitted) - 1;
        let chip_word = (column & mask) << fitted | (row & mask);
        let base = if bank == 0 { 0 } else { self.physical[0] };
        Some((base + (chip_word << 1 | (address & 1))) as usize)
    }
}

#[cfg(test)]
mod tests;
