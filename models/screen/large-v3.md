# Full Whisper Large-v3 on the Turbo clips

Test whether full Large-v3 meets the [approved thresholds](README.md)
in English and Mexican Spanish. Keep Turbo as the comparison model if
Large-v3 misses any target. Neither model ships based on synthetic tests.

Use [ggml-large-v3.bin](https://huggingface.co/ggerganov/whisper.cpp/blob/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3.bin)
from the MIT-licensed whisper.cpp model repository. Verify 3095033483 bytes
and SHA-256 `64d182b440b98d5203c4f9bd541544d84c605196c4f7b845dfa11fb23594d1e2`.

Reproduce the [greedy baseline](README.md#compare-one-synthetic-clip)
with only the model file changed. Verify all 648 hashes. Use the same
whisper.cpp release build with Metal, explicit language, no prompt,
no translation and no temperature fallback. Run one pass per clip.
Keep empty and repeated text. Missing outputs invalidate the run.

Compare the saved [Turbo results](results.md) with the same scorer.
Check individual dose changes even when totals match. Count raw output
on silence and noise before applying any speech filter. Score the 80
[short reply controls](context.md) separately with three threads as in
the original run.

## English results

On MacBookPro18,3 running macOS 26.7.3, whisper.cpp reported 32 decoder
layers for Large-v3 and four for Turbo. The table counts errors per
reference word and correct matches per opportunity. Each exchange has
one dose, one interval in days, one negation and one medication name.

| Input | Model | Word errors | Doses | Days | Negations | Names |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Clear | Turbo | 78/4614 | 151/153 | 153/153 | 153/153 | 88/153 |
| Clear | Large-v3 | 45/4614 | 152/153 | 153/153 | 153/153 | 121/153 |
| Room | Turbo | 115/4614 | 152/153 | 153/153 | 153/153 | 67/153 |
| Room | Large-v3 | 67/4614 | 152/153 | 153/153 | 153/153 | 104/153 |

- Both models wrote 15 mg for the scripted 50 mg on clear 044.
  Large-v3 recovered 30 milligrams on clear 031.
- Room dose totals hide a regression. Large-v3 restored the plural unit
  on 089 but changed 50 mg to 15 mg on 053.
- Large-v3 omitted escitalopram on room 015 and 148. On room 057 it
  wrote "glyphosate" for glipizide. A list of known medications would
  miss that error. Both models added "20" before "notes" on room 113.
- Large-v3 wrote 30 words in ten minutes without speech, down from 40
  with Turbo. Both exceeded the limit of five.
