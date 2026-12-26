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
