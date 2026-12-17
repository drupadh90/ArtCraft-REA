# BeatGrid Clean-Room Target (`examples/beatgrid`)

Target B source specification representing a clean-room tempo/cue-marker engine used to demonstrate **multi-product feature blending** alongside [`../pulseframe`](../pulseframe/README.md).

## Tempo Spec Notes (`#tempo-spec`, `#swing-notes`)
- Fixed-BPM frame interval: `frames_per_beat = (60.0 / bpm) * sample_rate`.
- Cue quantization: snaps any sample offset to the nearest grid tick.
- Swing: linear subdivision offset; non-linear triplet curves quarantined in `unknowns`.
