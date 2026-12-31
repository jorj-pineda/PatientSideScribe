# Qwen3-ASR on synthetic visits

Compare the Apache-2.0 [0.6B](https://huggingface.co/Qwen/Qwen3-ASR-0.6B)
and [1.7B](https://huggingface.co/Qwen/Qwen3-ASR-1.7B) models with
unprompted Turbo on the [same subset](vocabulary.md). Use original
16 kHz mono recordings, 320 speech clips and 40 shared silence and noise
controls per model. Verify the source hashes. Keep empty and repetitive
outputs. Missing clips invalidate a run.

Use the following 4-bit conversions with MLX Audio 0.6.13 and MLX 0.33.0.
Run each model separately. Set the script language, temperature zero,
one clip per request and a 256-token ceiling. Report any capped outputs.
Use no hotwords, context, enhancement, translation or speech gate.

- [0.6B](https://huggingface.co/mlx-community/Qwen3-ASR-0.6B-4bit/tree/313d850181767edf09f00a9c289becca70e58cd0)
- [1.7B](https://huggingface.co/mlx-community/Qwen3-ASR-1.7B-4bit/tree/78a389c776a5483b2d0d4ea5494e11012e0d6159)

Score the [approved targets](README.md) in each language and condition.
Check other tracked medicines and changed numbers against scripts. Count
all words over quiet audio. Compare gains and losses on the same clips.
Any failed target rules out promotion. A pass would require a full screen,
timestamp checks and a separate assessment of desktop runtime support.

## Reproduction

I used MacBookPro18,3 with 16 GB of memory on macOS 26.7.3 and Python
3.12.13. I checked both conversions against their pinned repository
metadata, including SHA-256 for the weight files. Each model ran in a
separate process with the local snapshot and Hugging Face offline mode.
The inputs were the unmodified mono waveforms. Use the following with
`language` set to `en` or `es` and a fresh output path per clip.

```python
import soundfile as sf
from mlx_audio.stt.utils import load_model

model = load_model(snapshot_path)
samples, rate = sf.read(clip_path, dtype="float32")
assert rate == 16000 and samples.ndim == 1
result = model.generate(samples, language=language, temperature=0, max_tokens=256)
```

Compare `result.text` to the synthetic script with the existing
[normalization and scoring rules](README.md). The phrase check can
penalize paraphrases that preserve a negative. Exact name checks miss
drugs outside the 46 tracked names. These short scripts repeat across
voices and conditions. Results apply to these conversions and this
runtime. They do not establish performance on Windows, full precision
models or real visits.

## Results

**Keep Turbo as the evaluation baseline.** Neither Qwen model met the
targets. The 1.7B model recognized more medication names, but it also
substituted a different tracked medicine in five clips and introduced dose errors.

Both runs returned all 360 outputs. I matched the Turbo scores for
every speech clip to the previous comparison. Each row below covers
80 exchanges, 40 per voice set. Counts are correct out of 80 except
for the last column, which counts clips containing another tracked
medicine. Pairs require both dose with unit and interval in days.

| Language | Audio | Model | Word error | Names | Dose | Days | Pairs | Negation | Other drug |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| English | Clear | Turbo | 1.37% | 53 | 79 | 80 | 79 | 80 | 0 |
| English | Clear | 0.6B | 2.49% | 39 | 80 | 80 | 80 | 80 | 0 |
| English | Clear | 1.7B | 0.91% | 61 | 80 | 80 | 80 | 80 | 0 |
| English | Room | Turbo | 2.49% | 38 | 80 | 80 | 80 | 80 | 0 |
| English | Room | 0.6B | 5.72% | 27 | 79 | 80 | 79 | 77 | 0 |
| English | Room | 1.7B | 3.15% | 52 | 80 | 79 | 79 | 80 | 1 |
| Mexican Spanish | Clear | Turbo | 3.90% | 50 | 77 | 75 | 72 | 74 | 0 |
| Mexican Spanish | Clear | 0.6B | 9.55% | 27 | 70 | 74 | 65 | 55 | 1 |
| Mexican Spanish | Clear | 1.7B | 5.89% | 52 | 76 | 80 | 76 | 69 | 2 |
| Mexican Spanish | Room | Turbo | 6.49% | 36 | 80 | 75 | 75 | 68 | 0 |
| Mexican Spanish | Room | 0.6B | 18.32% | 21 | 67 | 67 | 54 | 55 | 0 |
| Mexican Spanish | Room | 1.7B | 16.19% | 41 | 75 | 77 | 72 | 63 | 2 |

### What changed on the same clips

- Relative to Turbo, 0.6B gained 17 English names and lost 42. It
  gained six Spanish names and lost 44. In macOS English room028 it
  wrote 70 mg for 80 mg. In macOS Spanish clear015 it substituted
  citalopram for escitalopram.
- The 1.7B model gained 38 English names and lost 16. It gained 25
  Spanish names and lost 18. It substituted sertraline for cetirizine
  in macOS English room036, fluoxetina for duloxetina in Piper Spanish
  room009 and citalopram for escitalopram in three Spanish clips.
- In macOS Spanish room012, 1.7B wrote 350 mg for 150 mg. In room022
  it retained 500 mg but added an unscripted 20 mg after breakfast.
  A matching dose alone cannot detect extra instructions.

### Silence and noise

Each language has ten repeats of the same 30 seconds of digital silence
and ten 30-second noise clips. The limit is five words per ten minutes.

| Language | Turbo | 0.6B | 1.7B |
|---|---:|---:|---:|
| English | 40 | 29 | 190 |
| Mexican Spanish | 20 | 97 | 1,290 |

The 1.7B Spanish run repeated "No" 128 times on each silence input
and returned "el" once per noise clip. Only those ten identical silence
inputs reached the token ceiling. The count includes truncation and
does not estimate uncapped output. No control contained a tracked drug.
No speech output reached the ceiling.
