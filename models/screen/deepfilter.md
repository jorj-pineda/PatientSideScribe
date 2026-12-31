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

## Reproduction notes

I used MacBookPro18,3 on macOS 26.7.3, SciPy 1.18.1 and NumPy 2.5.5.
The Apple silicon executable had SHA-256
`4601e7f4e4c03e59a4c5b5000216ef3add3e808799cfccd95e14e83ea4611081`.
Verbose startup identified `DeepFilterNet3_onnx.tar.gz`. The
[upstream license statement](https://github.com/Rikorose/DeepFilterNet/tree/v0.5.6#license)
covers code under MIT or Apache-2.0. This screen does not redistribute
the binary or establish separate rights to ship the weights.

Use `scipy.signal.resample` on float64 samples divided by 32768.
Write the upsampled array as float32. Run the following command per clip.

```sh
deep-filter -D -o enhanced input.wav
```

Read the enhanced signed 16-bit samples, divide by 32768 and append
zeros to match the padded 48 kHz input length. Resample to the padded
16 kHz length and discard the first and last 1,600 samples. Multiply
by 32768 and round to nearest before clamping. Use the resulting copy
only for the [unprompted baseline command](README.md#compare-one-synthetic-clip).

## Results

**Keep DeepFilterNet3 off.** It reduced noise but left English medication
accuracy unchanged and lost five correct names overall in Mexican Spanish.
Room word error increased in both languages.

I verified the Turbo and source audio hashes and matched all 320 baseline
scores to the previous study. All 360 enhanced clips retained their sample
counts. The resampling bypass recovered every original sample. Delay
compensation removed 1,440 samples at 48 kHz from each padded clip.
Cross-correlation peaked at zero lag on all 320 speech clips. This checks
overall alignment only. The median RMS level of the ten noise-only clips
per language fell by about 41 dB in each language.

Each cell shows original / enhanced. Counts are correct out of 80,
combining 40 macOS and 40 Piper exchanges. Pairs require both the dose
with unit and the interval in days. Negation uses the earlier phrase check.

| Language | Audio | Names | Dose | Days | Pairs | Negation | Word error % |
|---|---|---:|---:|---:|---:|---:|---:|
| English | Clear | 53 / 51 | 79 / 79 | 80 / 80 | 79 / 79 | 80 / 80 | 1.37 / 1.58 |
| English | Room | 38 / 40 | 80 / 79 | 80 / 80 | 80 / 79 | 80 / 79 | 2.49 / 2.78 |
| Mexican Spanish | Clear | 50 / 50 | 77 / 77 | 75 / 75 | 72 / 72 | 74 / 73 | 3.90 / 3.66 |
| Mexican Spanish | Room | 36 / 31 | 80 / 80 | 75 / 78 | 75 / 78 | 68 / 68 | 6.49 / 8.35 |

- English gained five correct spellings and lost five. Spanish gained six
  and lost eleven. Neither run introduced a different exact name from
  the 46 tracked medicines in this sample.
- In Piper English room014, "200 milligrams" became "200 millibrains".
  Spanish room audio gained four correct intervals and lost one.
- The phrase check penalized "I had no questions" in macOS English
  room004 and singular "mareo" in macOS Spanish clear034. Both retained
  the negative. In macOS Spanish room006, "No me dolió" became
  "No me duró", changing the meaning despite retaining "No".
- Each language included ten minutes of silence and noise. English
  remained at 40 invented words. Spanish rose from 20 to 24 when one
  "Gracias" became "Gracias por ver el video". All exceeded the limit
  of five. No control contained an exact tracked medicine.

These short synthetic scripts repeat across voices and conditions. The
48 kHz input came from upsampled 16 kHz fixtures. This screen cannot
predict results for native full-band audio or real visits.
