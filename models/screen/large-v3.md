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

## Mexican Spanish results

| Input | Model | Word errors | Doses | Days | Negations | Names |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Clear | Turbo | 202/4078 | 151/151 | 133/151 | 135/151 | 92/151 |
| Clear | Large-v3 | 186/4078 | 148/151 | 137/151 | 140/151 | 104/151 |
| Room | Turbo | 248/4078 | 151/151 | 132/151 | 138/151 | 79/151 |
| Room | Large-v3 | 228/4078 | 150/151 | 133/151 | 141/151 | 94/151 |

- Large-v3 wrote "10.000 gramos" for 10 mg on clear 039 and "80 mil
  gramos" for 80 mg on clear 067. It dropped the whole answer on clear
  091 and wrote "cinco miligramos" for 25 mg on room 099.
- Large-v3 returned citalopram for escitalopram on clear 015, 079, 115
  and 148 and room 079 and 148. Turbo had four exact substitutions on
  those same clips and two near misses. The check tracks 46 exact names
  per language and cannot rule out other substitutions.
- Large-v3 matched 285 of 302 number and unit pairs in clear audio and
  283 of 302 in room noise. Both fall below target. On 13 room clips,
  it wrote "vidas" for "días".
- Both models wrote "Gracias" on all 20 clips without speech. The saved
  speech filter rejects every isolated silence and noise clip in both
  languages. It cannot address inventions within speech.

## Short replies

Each cell counts matches out of ten under the [answer rule](answers.py).
A silent control checks for a yes or no answer only.

| Reply | English Turbo | English Large-v3 | Spanish Turbo | Spanish Large-v3 |
| --- | ---: | ---: | ---: | ---: |
| Isolated no | 6 | 8 | 0 | 1 |
| No after a question | 8 | 9 | 2 | 2 |
| Yes after a question | 9 | 9 | 5 | 4 |
| No answer word on silent controls | 10 | 10 | 10 | 10 |

Large-v3 changed two isolated Spanish replies from "No" to "No sé".

## Decision

Keep Turbo as the baseline. Large-v3 reduced word errors in every
condition but missed every medication spelling target and introduced
Spanish dose errors. Neither model qualifies.

All hashes matched and all 728 outputs were present. These repeated
synthetic scripts measure agreement with the written references.
Independent listeners still need to check what the voices actually said.
These results establish neither real-room accuracy nor Windows performance.
