# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.6](https://github.com/emu198x/atari-st-glue-mmu/compare/emu198x-atari-st-glue-mmu-v0.1.5...emu198x-atari-st-glue-mmu-v0.1.6) - 2026-12-29

### Performance

- run the GLUE through many cycles at once

## [0.1.5](https://github.com/emu198x/atari-st-glue-mmu/compare/emu198x-atari-st-glue-mmu-v0.1.4...emu198x-atari-st-glue-mmu-v0.1.5) - 2026-12-24

### Fixed

- End an open bottom border at vertical sync

## [0.1.4](https://github.com/emu198x/atari-st-glue-mmu/compare/emu198x-atari-st-glue-mmu-v0.1.3...emu198x-atari-st-glue-mmu-v0.1.4) - 2026-12-24

### Fixed

- move the blank interrupts to where programs expect them

## [0.1.3](https://github.com/emu198x/atari-st-glue-mmu/compare/emu198x-atari-st-glue-mmu-v0.1.2...emu198x-atari-st-glue-mmu-v0.1.3) - 2026-12-24

### Added

- open the borders when a program changes frequency mid-line

## [0.1.2] - 2026-11-30

### Changed

- Released from its own repository, [emu198x/atari-st-glue-mmu](https://github.com/emu198x/atari-st-glue-mmu), with its history. No change to the code.

## [0.1.1] - 2026-11-03

### Added

- `physical_banks()`: the RAM fitted in each bank, independent of how the
  guest configured the MMU, so a fixed ST configuration can be checked.

### Added

- The ST GLUE and MMU: 50, 60 and 71 Hz line and frame timing, display
  enable, the HBL and VBL interrupts, the timer B input, the video base and
  counter with one fetch every four cycles, the memory configuration register
  with STF DRAM row/column mapping, and the DMA address counter.
- First release, at 0.1.0, under the `emu198x-atari-st-glue-mmu` name. Until now the crate was
  `atari-st-glue-mmu`, versioned with the Emu198x suite and unpublished.
