use super::*;

const K: u32 = 1024;

/// Tick to the start of `line`, from wherever the chip is.
fn run_to(glue: &mut GlueMmu, line: u16, cycle: u16) {
    while glue.position() != (line, cycle) {
        glue.tick();
    }
}

fn frame_cycles(glue: &mut GlueMmu) -> u64 {
    let start = glue.frames();
    run_to(glue, 0, 0);
    let mut cycles = 0;
    while glue.frames() == start + 1 {
        glue.tick();
        cycles += 1;
        if glue.position() == (0, 0) {
            break;
        }
    }
    cycles
}

#[test]
fn a_50_hz_frame_is_313_lines_of_512_cycles() {
    let mut glue = GlueMmu::new(512 * K, 0);
    glue.tick();
    assert_eq!(frame_cycles(&mut glue), 313 * 512);
}

#[test]
fn a_60_hz_frame_is_263_lines_of_508_cycles() {
    let mut glue = GlueMmu::new(512 * K, 0);
    glue.write(0x20A, 0x00);
    glue.tick();
    assert_eq!(frame_cycles(&mut glue), 263 * 508);
}

#[test]
fn high_resolution_runs_the_71_hz_monitor() {
    let mut glue = GlueMmu::new(512 * K, 0);
    glue.set_resolution(2);
    glue.tick();
    assert_eq!(frame_cycles(&mut glue), 501 * 224);
}

#[test]
fn a_displayed_line_fetches_eighty_words_one_every_four_cycles() {
    let mut glue = GlueMmu::new(512 * K, 0);
    glue.write(0x201, 0x07);
    glue.write(0x203, 0x80);
    // Run a whole frame so the counter has reloaded from the base.
    for _ in 0..313 * 512 {
        glue.tick();
    }
    run_to(&mut glue, 63, 0);
    let mut fetches = Vec::new();
    for cycle in 0..512u16 {
        glue.tick();
        if let Some(address) = glue.take_fetch() {
            fetches.push((cycle, address));
        }
        assert_eq!(glue.display_enable(), (56..376).contains(&cycle));
    }
    assert_eq!(fetches.len(), 80);
    assert_eq!(fetches[0], (56, 0x07_8000));
    assert_eq!(fetches[1], (60, 0x07_8002));
    assert_eq!(fetches[79].1, 0x07_8000 + 158);
}

#[test]
fn no_fetches_outside_the_display_lines() {
    let mut glue = GlueMmu::new(512 * K, 0);
    run_to(&mut glue, 62, 0);
    for _ in 0..512 {
        glue.tick();
        assert!(glue.take_fetch().is_none());
    }
    run_to(&mut glue, 263, 0);
    for _ in 0..512 {
        glue.tick();
        assert!(glue.take_fetch().is_none());
    }
}

#[test]
fn the_counter_reloads_three_lines_before_the_frame_ends() {
    let mut glue = GlueMmu::new(512 * K, 0);
    glue.write(0x201, 0x01);
    run_to(&mut glue, 310, 56);
    assert_eq!(glue.read(0x205), Some(0x00));
    glue.tick();
    assert_eq!(glue.read(0x205), Some(0x01));
    assert_eq!(glue.read(0x207), Some(0x00));
    assert_eq!(glue.read(0x209), Some(0x00));
}

/// With the bottom border open, vertical sync ends the display at cycle 22 of
/// the third-last line. *Dark Side of the Spoon* (Unlimited Matricks, 1991)
/// waits for the counter to move from the base, so it has to start there.
#[test]
fn vertical_sync_ends_a_display_with_the_bottom_border_open() {
    let mut glue = GlueMmu::new(512 * K, 0);
    glue.write(0x201, 0x07);
    run_to(&mut glue, 262, 480);
    glue.write(0x20A, 0x00);
    run_to(&mut glue, 263, 20);
    glue.write(0x20A, 0x02);
    glue.take_fetch();

    let mut fetched = Vec::new();
    while glue.position().0 != 0 {
        let line = glue.position().0;
        glue.tick();
        if glue.take_fetch().is_some() && fetched.last() != Some(&line) {
            fetched.push(line);
        }
    }
    assert_eq!(fetched, (263..=309).collect::<Vec<_>>());

    run_to(&mut glue, 63, 0);
    assert_eq!(glue.read(0x205), Some(0x07), "counter, high byte");
    assert_eq!(glue.read(0x207), Some(0x00), "counter, middle byte");
    assert_eq!(glue.read(0x209), Some(0x00), "counter, low byte");
}

#[test]
fn hbl_ends_every_line_and_vbl_comes_once_a_frame() {
    let mut glue = GlueMmu::new(512 * K, 0);
    let (mut hbls, mut vbls) = (0, 0);
    let mut vbl_at = None;
    for _ in 0..313 * 512 {
        glue.tick();
        if glue.take_hbl() {
            hbls += 1;
            assert_eq!(glue.position().1, 509);
        }
        if glue.take_vbl() {
            vbls += 1;
            vbl_at = Some(glue.position());
        }
    }
    assert_eq!(hbls, 313);
    assert_eq!(vbls, 1);
    // Position is read after the tick, so each pulse is one cycle behind it.
    assert_eq!(vbl_at, Some((0, 61)));
}

#[test]
fn hbl_follows_the_length_the_line_turns_out_to_be() {
    // A 60 Hz line is four cycles shorter, so its HBL is four cycles earlier.
    let mut glue = GlueMmu::new(512 * K, 0);
    glue.write(0x20A, 0);
    run_to(&mut glue, 1, 0);
    glue.take_hbl();
    while !glue.take_hbl() {
        glue.tick();
    }
    assert_eq!(glue.position(), (1, 505));
}

#[test]
fn timer_b_input_lags_display_enable_by_24_cycles() {
    let mut glue = GlueMmu::new(512 * K, 0);
    run_to(&mut glue, 63, 375);
    glue.tick(); // cycle 375: last DE cycle
    assert!(glue.display_enable());
    for _ in 0..24 {
        glue.tick();
        assert!(glue.timer_b_input());
    }
    glue.tick();
    assert!(!glue.timer_b_input());
}

/// Bytes fetched on a 50 Hz line of the display with these register writes,
/// each made after the cycle before the given one.
fn line_bytes(wakestate: Wakestate, writes: &[(u16, u16, u8)]) -> usize {
    let mut glue = GlueMmu::new(512 * K, 0);
    glue.set_wakestate(wakestate);
    run_to(&mut glue, 99, 480);
    let mut words = 0;
    loop {
        let (line, cycle) = glue.position();
        for &(at, register, value) in writes {
            let on_line = if at >= 480 { 99 } else { 100 };
            if (line, cycle) == (on_line, at) {
                match register {
                    0x260 => glue.set_resolution(value),
                    _ => assert!(glue.write(register, value)),
                }
            }
        }
        glue.tick();
        words += usize::from(glue.take_fetch().is_some());
        if glue.position() == (101, 0) {
            return words * 2;
        }
    }
}

const SYNC: u16 = 0x20A;
const RESOLUTION: u16 = 0x260;

/// The line lengths of "ST STE Scanlines" (AtariForumWiki), which its authors
/// saw on real STs. Writes sit 8 cycles before the positions it gives.
#[test]
fn register_changes_around_the_tests_make_the_known_line_lengths() {
    let left = [(504, RESOLUTION, 2), (0, RESOLUTION, 0)];
    let right = [(368, SYNC, 0), (376, SYNC, 2)];
    let stop = [(156, RESOLUTION, 2), (164, RESOLUTION, 0)];
    let start_60 = [(40, SYNC, 0), (46, SYNC, 2)];
    let end_60 = [(360, SYNC, 0), (368, SYNC, 2)];
    let never = [(48, SYNC, 0), (56, SYNC, 2)];
    for (writes, bytes) in [
        (vec![], 160),
        (left.to_vec(), 186),
        (right.to_vec(), 204),
        ([left, right].concat(), 230),
        (stop.to_vec(), 54),
        ([left, stop].concat(), 80),
        (start_60.to_vec(), 162),
        (end_60.to_vec(), 158),
        ([start_60, stop].concat(), 56),
        ([start_60, right].concat(), 206),
        ([left, end_60].concat(), 184),
        (never.to_vec(), 0),
    ] {
        assert_eq!(line_bytes(Wakestate::Three, &writes), bytes, "{writes:?}");
    }
}

#[test]
fn the_wakestate_decides_how_late_a_write_counts() {
    // Sync writes 0 and 2 cycles after the 60 Hz start, resolution writes 0, 2
    // and 4 cycles after the 50 Hz end.
    let sync = |late: u16| [(40, SYNC, 0), (44 + late, SYNC, 2)];
    let high = |late: u16| [(368 + late, RESOLUTION, 2), (376 + late, RESOLUTION, 0)];
    for (state, sync_counts, resolution_counts) in [
        (Wakestate::One, [true, false], [true, false, false]),
        (Wakestate::Two, [true, true], [true, true, true]),
        (Wakestate::Three, [true, false], [true, true, false]),
        (Wakestate::Four, [true, true], [true, true, false]),
    ] {
        for (late, counts) in [0u16, 2].into_iter().zip(sync_counts) {
            let expected = if counts { 160 } else { 162 };
            assert_eq!(line_bytes(state, &sync(late)), expected, "{state:?} {late}");
        }
        for (late, counts) in [0, 2, 4].into_iter().zip(resolution_counts) {
            let expected = if counts { 204 } else { 160 };
            assert_eq!(line_bytes(state, &high(late)), expected, "{state:?} {late}");
        }
    }
}

#[test]
fn the_vertical_borders_open_with_a_60_hz_moment_before_the_line() {
    let displayed = |changes: &[u16]| {
        let mut glue = GlueMmu::new(512 * K, 0);
        run_to(&mut glue, 1, 0);
        let mut words = 0;
        while glue.position() != (0, 0) {
            let (line, cycle) = glue.position();
            if changes.contains(&line) {
                match cycle {
                    480 => assert!(glue.write(SYNC, 0)),
                    500 => assert!(glue.write(SYNC, 2)),
                    _ => {}
                }
            }
            glue.tick();
            words += usize::from(glue.take_fetch().is_some());
        }
        assert_eq!(glue.frames(), 1, "the frame keeps its 313 lines");
        words / 80
    };
    assert_eq!(displayed(&[]), 200);
    assert_eq!(displayed(&[33]), 229, "upper border");
    assert_eq!(displayed(&[262]), 247, "lower border, up to vertical sync");
}

#[test]
fn a_line_takes_its_length_from_the_frequency_at_position_54() {
    let mut glue = GlueMmu::new(512 * K, 0);
    run_to(&mut glue, 100, 40);
    glue.write(SYNC, 0);
    run_to(&mut glue, 100, 60);
    assert_eq!(glue.frequency(), Frequency::Hz60);
    assert_eq!(glue.frame_frequency(), Frequency::Hz50);
    glue.write(SYNC, 2);
    let start = (0..).take_while(|_| {
        glue.tick();
        glue.position().0 == 100
    });
    assert_eq!(60 + start.count() + 1, 508);
}

#[test]
fn the_raster_state_is_only_needed_after_a_change() {
    let mut glue = GlueMmu::new(512 * K, 0);
    for _ in 0..313 * 512 * 2 {
        glue.tick();
        assert_eq!(glue.raster_state(), None, "{:?}", glue.position());
    }
    let restore = |glue: &GlueMmu| {
        let json = serde_json::to_string(glue).expect("serde round trip");
        let mut back: GlueMmu = serde_json::from_str(&json).expect("serde round trip");
        back.set_raster_state(glue.raster_state().cloned());
        back
    };
    // Save at every cycle around both switches of an opened right border.
    run_to(&mut glue, 100, 360);
    for _ in 0..160 {
        match glue.position() {
            (100, 368) => assert!(glue.write(SYNC, 0)),
            (100, 376) => assert!(glue.write(SYNC, 2)),
            _ => {}
        }
        let mut back = restore(&glue);
        let mut original = glue.clone();
        for _ in 0..600 {
            original.tick();
            back.tick();
            let fetch = original.take_fetch();
            assert_eq!(back.take_fetch(), fetch, "{:?}", glue.position());
            assert_eq!(back.position(), original.position());
        }
        glue.tick();
    }
}

#[test]
fn registers_read_back_with_the_stf_masks() {
    let mut glue = GlueMmu::new(512 * K, 0);
    assert!(glue.write(0x001, 0xFA));
    assert_eq!(glue.read(0x001), Some(0x0A));
    glue.write(0x201, 0xFF);
    assert_eq!(glue.read(0x201), Some(0x3F));
    glue.write(0x20A, 0xFF);
    assert_eq!(glue.read(0x20A), Some(0xFF));
    glue.write(0x205, 0x12);
    assert_eq!(glue.read(0x205), Some(0x00), "the counter is read-only");
    glue.write(0x609, 0x01);
    glue.write(0x60B, 0x23);
    glue.write(0x60D, 0x45);
    assert_eq!(glue.dma_address(), 0x01_2344, "DMA addresses are even");
    glue.advance_dma(512);
    assert_eq!(glue.read(0x60B), Some(0x25));
    assert_eq!(glue.read(0x203), Some(0));
    assert!(!glue.write(0x100, 0));
    assert_eq!(glue.read(0x100), None);
}

#[test]
fn a_matching_configuration_maps_ram_straight_through() {
    let mut glue = GlueMmu::new(512 * K, 512 * K);
    glue.set_config(glue.matching_config());
    assert_eq!(glue.config(), 0x05);
    assert_eq!(glue.translate(0x01_2345), Some(0x01_2345));
    assert_eq!(glue.translate(0x08_0010), Some(0x08_0010), "bank 1");
    assert_eq!(glue.translate(0x10_0000), None, "past both banks");
}

#[test]
fn a_2_mb_configuration_over_512_kb_chips_drops_the_top_row_and_column_bits() {
    let mut glue = GlueMmu::new(512 * K, 0);
    glue.set_config(0x0A);
    for address in [0x0000_0400u32, 0x0001_2345, 0x0007_FFFE, 0x000F_F800] {
        let expected = ((address & 0xF_F800) >> 1) | (address & 0x3FF);
        assert_eq!(
            glue.translate(address),
            Some(expected as usize),
            "{address:#x}"
        );
    }
}

#[test]
fn a_512_kb_configuration_over_2_mb_chips_drives_a10_and_a19_on_the_spare_lines() {
    let mut glue = GlueMmu::new(2048 * K, 0);
    glue.set_config(0x04);
    for address in [0x0000_0400u32, 0x0001_2345, 0x0007_FFFE] {
        let expected = ((address & 0xF_FC00) << 1) | (address & 0x7FF);
        assert_eq!(
            glue.translate(address),
            Some(expected as usize),
            "{address:#x}"
        );
    }
}

#[test]
fn a_128_kb_configuration_over_2_mb_chips() {
    let mut glue = GlueMmu::new(2048 * K, 0);
    glue.set_config(0x00);
    let address = 0x0001_5A5Au32;
    let expected = ((address & 0x7_FE00) << 2) | (address & 0x7FF);
    assert_eq!(glue.translate(address), Some(expected as usize));
}

#[test]
fn an_empty_bank_answers_nothing() {
    let mut glue = GlueMmu::new(512 * K, 0);
    glue.set_config(0x05);
    assert_eq!(glue.translate(0x08_0000), None);
    assert_eq!(glue.physical_ram(), 512 * 1024);
    assert_eq!(glue.matching_config(), 0x04);
}

#[test]
fn state_round_trips_through_serde() {
    let mut glue = GlueMmu::new(1024 * K, 0);
    for _ in 0..1000 {
        glue.tick();
    }
    let json = serde_json::to_string(&glue).expect("serde round trip");
    let back: GlueMmu = serde_json::from_str(&json).expect("serde round trip");
    assert_eq!(back.position(), glue.position());
}

/// A small repeatable source of test values.
#[derive(Clone)]
struct Lottery(u32);

impl Lottery {
    fn draw(&mut self, below: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % below
    }
}

/// Everything a host can see of the chip, and its history.
fn visible(glue: &GlueMmu) -> String {
    format!("{glue:?}")
}

/// Write the sync or resolution register the way border-opening programs do:
/// mostly a moment at another timing, sometimes for good.
fn meddle(glue: &mut GlueMmu, lottery: &mut Lottery) {
    match lottery.draw(4) {
        0 => {
            glue.write(0x20A, 0x02);
        }
        1 => {
            glue.write(0x20A, 0x00);
        }
        2 => glue.set_resolution(0),
        _ => glue.set_resolution(lottery.draw(3) as u8),
    }
}

#[test]
fn steady_cycles_in_one_step_match_single_cycles() {
    let mut lottery = Lottery(0x1234_5678);
    let mut one_by_one = GlueMmu::new(512 * K, 0);
    one_by_one.set_config(one_by_one.matching_config());
    one_by_one.write(0x201, 0x3F);
    one_by_one.write(0x203, 0xE0);
    let mut in_steps = one_by_one.clone();
    let (mut words, mut stepped) = (0, 0u32);
    for turn in 0..400_000 {
        // Long untouched spells, then frames full of register writes.
        if turn % 100_000 > 40_000 && lottery.draw(12) == 0 {
            meddle(&mut one_by_one, &mut lottery.clone());
            meddle(&mut in_steps, &mut lottery);
            lottery.draw(2);
        }
        let steady = in_steps.steady_cycles();
        let cycles = steady.min(1 + lottery.draw(200)).max(1);
        let enabled = in_steps.display_enable();
        let start = in_steps.position().1;
        let mut address = in_steps.video_counter();
        for cycle in u32::from(start)..u32::from(start) + cycles {
            one_by_one.tick();
            if steady > 0 {
                assert_eq!(one_by_one.display_enable(), enabled);
                let expected = (enabled && cycle.is_multiple_of(4)).then_some(address);
                assert_eq!(one_by_one.fetch, expected);
                if expected.is_some() {
                    address = (address + 2) & 0x3F_FFFE;
                    words += 1;
                }
            }
        }
        if steady > 0 {
            in_steps.run_steady(cycles);
            stepped += cycles;
        } else {
            in_steps.tick();
        }
        assert_eq!(visible(&in_steps), visible(&one_by_one), "turn {turn}");
    }
    assert!(words > 10_000 && stepped > 1_000_000, "{words} {stepped}");
}

#[test]
fn nothing_reaches_the_cpu_in_quiet_cycles() {
    let mut lottery = Lottery(0x0BAD_CAFE);
    let mut glue = GlueMmu::new(512 * K, 0);
    glue.tick();
    let (mut longest, mut longest_for_timer_b) = (0, 0);
    for turn in 0..60_000 {
        if turn % 20_000 > 8_000 && lottery.draw(6) == 0 {
            meddle(&mut glue, &mut lottery);
        }
        let quiet = glue.quiet_cycles(false);
        let timer_b_quiet = glue.quiet_cycles(true);
        assert!(timer_b_quiet <= quiet);
        longest = longest.max(quiet);
        longest_for_timer_b = longest_for_timer_b.max(timer_b_quiet);
        let (hbl, vbl) = (glue.hbl, glue.vbl);
        let input = glue.timer_b_input();
        let line = glue.position().0;
        for cycle in 0..quiet {
            glue.tick();
            assert_eq!(
                (glue.hbl, glue.vbl),
                (hbl, vbl),
                "turn {turn} cycle {cycle}"
            );
            assert!(cycle + 1 == quiet || glue.position().0 == line);
            if cycle < timer_b_quiet {
                assert_eq!(glue.timer_b_input(), input, "turn {turn} cycle {cycle}");
            }
        }
        glue.take_hbl();
        glue.take_vbl();
        for _ in 0..1 + lottery.draw(8) {
            glue.tick();
        }
    }
    assert!(
        longest > 440 && longest_for_timer_b > 100,
        "{longest} {longest_for_timer_b}"
    );
}

#[test]
fn may_fetch_covers_every_word_fetched() {
    let mut lottery = Lottery(0x5EED_5EED);
    for config in [0x04, 0x00, 0x05] {
        let mut glue = GlueMmu::new(512 * K, 0);
        glue.set_config(config);
        let mut refused = 0;
        for _ in 0..4_000 {
            if lottery.draw(64) == 0 {
                glue.write(0x203, lottery.draw(256) as u8);
            }
            let cycles = 1 + lottery.draw(400);
            let before = glue.clone();
            for _ in 0..cycles {
                glue.tick();
                if let Some(address) = glue.take_fetch() {
                    assert!(before.may_fetch(address, cycles));
                    assert!(before.may_fetch(address | 1, cycles));
                }
            }
            refused += u32::from(!before.may_fetch(lottery.draw(0x8_0000), cycles));
        }
        assert_eq!(refused > 3_000, config == 0x04, "{refused}");
    }
}
