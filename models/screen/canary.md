# Canary-1B-v2 on synthetic visits

Compare [NVIDIA Canary-1B-v2](https://huggingface.co/nvidia/canary-1b-v2)
with unprompted Turbo on the [same clips as Qwen3-ASR](qwen.md).
Use [Mediform’s 8-bit MLX conversion](https://huggingface.co/Mediform/canary-1b-v2-mlx-q8/tree/0b6b32ee10f30c89e3ead7249bb636445e3019ee).
NVIDIA and Mediform list [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
This study uses the converted weights locally without redistributing them.

Verify the model files and audio hashes. Use all 320 unmodified speech
clips and 40 shared controls. Run greedy decoding with punctuation and
capitalization, one clip per request and a 256-token ceiling. Set both
languages to the script language. Use no vocabulary hints, enhancement
or speech gate. Keep empty and repeated outputs. Report capped clips.
Missing outputs invalidate the run.

Apply the [approved targets](README.md) separately for English and
Mexican Spanish in clear and simulated room audio. Count exact names
gained and lost, check other tracked names and inspect number errors.
A failure rules out this configuration. Passing would require a full
screen and separate timestamp and platform checks.

## Results

**Keep Turbo as the evaluation baseline.** Canary returned empty text
on every isolated silence and noise clip. It matched all English doses,
intervals and negations, but exact medication spelling fell in every
group. Neither model meets the approved targets.

Each cell shows Turbo / Canary. Counts are correct out of 80 exchanges,
40 per voice set. Pairs require both dose with unit and interval in days.

| Language | Audio | Names | Dose | Days | Pairs | Negation | Word error % |
|---|---|---:|---:|---:|---:|---:|---:|
| English | Clear | 53 / 22 | 79 / 80 | 80 / 80 | 79 / 80 | 80 / 80 | 1.37 / 3.44 |
| English | Room | 38 / 11 | 80 / 80 | 80 / 80 | 80 / 80 | 80 / 80 | 2.49 / 4.23 |
| Mexican Spanish | Clear | 50 / 36 | 77 / 80 | 75 / 78 | 72 / 78 | 74 / 74 | 3.90 / 4.08 |
| Mexican Spanish | Room | 36 / 15 | 80 / 78 | 75 / 74 | 75 / 73 | 68 / 65 | 6.49 / 11.22 |

Compared with Turbo, Canary gained one English spelling and lost 59.
It gained five Spanish spellings and lost 40. Neither model produced
another exact name among the 46 tracked medicines on this subset.
That check misses phonetic errors such as "metaprolol" for metoprolol.

In macOS Spanish room000, Canary turned 250 mg into 150 mg and added
"2 centímetros" after the appointment interval. In room018 it kept only
the question, losing the reply including 20 mg of metformina. In room022
it changed nine days to forty. Some interval failures kept the numeral
but misspelled the unit, such as "14 dídas" in Piper Spanish clear000.

Each language had ten minutes without speech, including ten repeats of
digital silence and ten noise clips. Turbo produced 40 English words
and 20 Spanish words. Canary produced zero in both languages. Isolated
controls cannot establish behavior during pauses within visits.

## Reproduction and limitations

I used MacBookPro18,3 with macOS 26.7.3, MLX Audio 0.6.13 and MLX 0.33.0.
I checked the pinned config and weights against the repository hashes
and used the local snapshot with Hugging Face offline mode enabled.

```python
import mlx.core as mx
import soundfile as sf
from mlx_audio.stt.utils import load_model

model = load_model(snapshot_path)
samples, rate = sf.read(clip_path, dtype="float32")
assert rate == 16000 and samples.ndim == 1
result = model.generate(
    mx.array(samples), source_lang=language, target_lang=language,
    use_pnc=True, temperature=0, max_tokens=256,
)
```

Use `en` or `es` and score `result.text`. All 360 outputs were present
and none reached the token limit. I matched the 320 Turbo speech scores
against the earlier run. The runtime returned zero start and end times
for every clip, so these results cannot support playback by transcript
line. They cover this conversion on synthetic speech only. I did not
test Windows, real visits or NVIDIA's full-precision runtime.
