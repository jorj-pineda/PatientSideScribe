# DeepFilterNet3 before Turbo

Repeat the [noise reduction screen](denoise.md) with the embedded
DeepFilterNet3 model in the [v0.5.6 Apple silicon release](https://github.com/Rikorose/DeepFilterNet/releases/tag/v0.5.6).
Compare each enhanced clip to the saved original with unprompted greedy
Turbo. Use both synthetic voice sets, all 320 speech pairs and 40 shared
controls. Keep empty or repetitive outputs. Missing pairs invalidate the
run. Apply the [existing checks and thresholds](README.md) unchanged.
Any failure rules out this configuration. A pass would require a full run.

For each mono 16 kHz PCM clip, pad both ends with 100 ms of zeros and
use SciPy FFT resampling to write 48 kHz float32 audio. Start a fresh
process per file to isolate model state. Run `deep-filter -D` for delay
compensation with default suppression and no post-filter. Restore the
removed tail padding with zeros, resample to 16 kHz, remove both pads,
round and clamp to signed 16-bit PCM. Keep all originals untouched.
Check that bypassing the model through the float resampling path recovers
the original PCM exactly. Check speech alignment by cross-correlation.
