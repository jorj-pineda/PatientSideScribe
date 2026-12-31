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

## Compare one synthetic clip

Use whisper.cpp at `c331e9ca30b539cb5104150cabd654b6d6cd011c`. Build the
release CLI with Metal on Apple silicon. Verify the local Turbo file with
[the catalog verifier](../README.md). Use a fresh output directory per run.

```sh
model=/path/to/ggml-large-v3-turbo.bin
clip=/path/to/synthetic.wav
language=en
whisper-cli -m "$model" -l "$language" -bs 1 -bo 1 -nf -t 4 -otxt -of baseline -f "$clip"
whisper-cli -m "$model" -l "$language" -bs 1 -bo 1 -nf -t 4 -otxt -of prompted -f "$clip" \
  --prompt "$(cat "models/screen/$language.txt")"
```

Set `language=es` for Spanish. Keep translation off. Use the same two
outputs for the speech-gated conditions if the gate accepts the clip.
Otherwise score both gated conditions as empty and keep the ungated
outputs for comparison.

See [how Turbo compares with these targets and what is untested](turbo-status.md).

See the [paired results and failure examples](results.md).

See the [continuous visit and shorter prompt experiments](pauses.md).

See the [question context and beam search study](context.md).

See the [Parakeet comparison on the same clips](parakeet.md).

See the [full Whisper Large-v3 comparison](large-v3.md).

See the [Skydive AI listening comparison](skydive.md).

See the [paired Piper and macOS voice results](mac-voices.md).

See the [full macOS and Piper comparison](mac-full.md).

See the [Spanish medical Whisper comparison](medical.md).

See the [Turbo medication continuation experiment](continuations.md).

See the [Turbo uncertainty and replay study](uncertainty.md).

See the [Turbo and Large-v3 disagreement study](disagreement.md).

See the [medication vocabulary comparison across voices](vocabulary.md).

See the [noise reduction test on synthetic visits](denoise.md).

See the [DeepFilterNet3 speech enhancement study](deepfilter.md).

See the [Qwen3-ASR comparison with Turbo](qwen.md).

See the [NVIDIA Canary-1B-v2 comparison](canary.md).

See the [local Turbo adapter pilot](lora.md).

See the [500-sentence bilingual safety pilot](safety-pilot.md).

See the [paired pronunciation and medication study](pronunciation.md).

See the [blind AI listening check](blind-names.md).
