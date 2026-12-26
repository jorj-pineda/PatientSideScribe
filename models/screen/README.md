# Screen Whisper Large-v3 Turbo outside the app

Jorge approved these thresholds for English and Mexican Spanish separately.
Each condition must pass every check. Keep the model under evaluation if any fail.

| Check | Clear | Simulated room |
| --- | ---: | ---: |
| Word error rate | ≤10% | ≤15% |
| Correct number and unit | ≥98% | ≥95% |
| Correct negation | ≥98% | ≥95% |
| Correct medication spelling | ≥90% | ≥85% |
| Substitution of a different medicine | 0 | 0 |
| Invented medicine, number or instruction | 0 | 0 |
| Other invented words per ten minutes without speech | ≤5 | ≤5 |

Count word insertions, deletions and substitutions per reference word.
Ignore punctuation, case and accents. Expand integer digits and mg.
Score doses and days separately and together. Check for dropped or added
negations and changes to the negated statement. Count captions separately
as well as in the conservative total. Never rewrite model output.

## Paired controls

Use the same synthetic clips in four runs. Compare the original output,
a whole-clip speech gate, a fixed vocabulary prompt, and both together.
Reuse a transcript only when the model input and decoding are identical.
A rejected clip scores as empty, including any speech it loses. Missing
outputs invalidate the run. Do not trim speech or change timestamps.

Silero v6.2 receives 16 kHz mono samples in 512-sample frames with 64 samples
of context. Keep the whole clip if any frame reaches 0.5. Reset state per clip.
This tests isolated silence and noise. It cannot suppress a pause inside a visit.

Use [English](en.txt) or [Mexican Spanish](es.txt) for every clip in that
language, including silence. The first 30 names are in the scripts. The last
six never occur and test whether the prompt introduces them. Ten scripted
names per language stay outside the prompt. Report both groups. This tests
a known vocabulary and cannot establish accuracy on unseen visits.

## Run the speech check

Use Python 3.12 with numpy 2.5.5, soundfile 0.14.0 and onnxruntime 1.32.0
in a separate environment. These are developer tools only. Download the
[Silero v6.2 ONNX file](https://github.com/snakers4/silero-vad/raw/be95df9152c0d7618fa1edfeb296fc3dae32376f/src/silero_vad/data/silero_vad.onnx)
under its [MIT license](https://github.com/snakers4/silero-vad/blob/be95df9152c0d7618fa1edfeb296fc3dae32376f/LICENSE).
The script verifies the file before loading it. Run from the repository root.

```sh
python models/screen/speech.py silero.onnx silence.wav speech.wav noise.wav
```

The JSON list follows argument order. Expect `[false, true, false]` for
silence, clear speech and stationary noise with no speech. Check each
decision against the actual fixture label. A false negative loses speech.

Run `python models/screen/test_speech.py` to check the frame boundary and
input validation without downloading weights.
