# Studio-Blend Clean-Room Example (`examples/studio-blend` -> `examples/studio-blend-rs`)

Demonstrates **multi-product feature blending** + **custom feature injection** + **mandatory `localhost` preview**:

- **Target A ([`../pulseframe`](../pulseframe/README.md))**: Selected `parse_pulseframe` & `encode_pulseframe` + PFRM format parser and container state machine.
- **Target B ([`../beatgrid`](../beatgrid/README.md))**: Selected `snap_tempo_grid` capability.
- **Custom Feature Injection (`custom_features.json`)**: `loudness_guard` (`Loudness Guard`) added natively in Rust with HTTP route `POST /api/feature/loudness_guard`.
- **Mandatory `localhost` Preview**: Serves an interactive Studio UI on `http://localhost:8787` (`127.0.0.1:8787`) verified via `artcraft_rea preview-verify`.

## Reproduce & Preview on `localhost`

```bash
# 1. Blend PulseFrame + BeatGrid + Loudness Guard into one unified SpecManifest + merged ledger
PYTHONPATH=python-bridge/src python -m artcraft_rea blend \
  --name studio-blend-rs --kind web_app \
  --description "Unified clean-room audio container + BPM grid studio with Loudness Guard" \
  --source examples/pulseframe/spec.json:parse_pulseframe,encode_pulseframe --ledger examples/pulseframe/evidence.json \
  --source examples/beatgrid/spec.json:snap_tempo_grid --ledger examples/beatgrid/evidence.json \
  --custom-features examples/studio-blend/custom_features.json \
  --preview-title "ArtCraft-REA Studio Blend Preview" \
  --preview-port 8787 \
  --preview-marker "Loudness Guard" \
  --merged-ledger examples/studio-blend/evidence.json \
  --out examples/studio-blend/spec.json

# 2. Craft, stub-audit, test, and self-verify live localhost preview
PYTHONPATH=python-bridge/src python -m artcraft_rea craft \
  --ledger examples/studio-blend/evidence.json \
  --spec examples/studio-blend/spec.json \
  --out examples/studio-blend-rs --force --verify-preview

# 3. Start or stop manual localhost preview
cargo run --manifest-path examples/studio-blend-rs/Cargo.toml -- serve --port 8787
# Stop with Ctrl+C
```
