# Short prompts and pauses inside synthetic visits

Keep the [approved thresholds and scoring rules](README.md). Use every
clip. Compare no prompt, the original prompt and a fixed eight-name prompt
in [English](short-en.txt) and [Mexican Spanish](short-es.txt). The short
list includes six scripted names and two absent names. Track citalopram
even though the short list omits it. Compare those same six names across
all settings. This is an exploratory rerun on familiar scripts.

## Continuous audio

For each language, join ten alternating clear and simulated room exchanges,
each followed by 30 seconds without speech, a separate synthetic “No” and
another 30 seconds without speech. End with one more exchange. Alternate
silence and stationary noise. Alternate the two reply voices and test each
at full level and 20 dB quieter. Preserve sample positions.

Run unprompted Turbo on the whole recording and on speech intervals.
Keep a frame at probability 0.5 or higher, pad both ends by 320 ms and
merge padded intervals separated by at most one second. Never join audio
across discarded pauses. Count missed replies separately from replies the
recognizer drops. Check for spurious intervals inside pauses, lost exchanges
and timestamp drift. A missing reply is a failure even if other metrics pass.

## Audit a synthetic visit

Use the [speech check environment](README.md#run-the-speech-check). Label
each source block before concatenating. Save a JSON array of rows in
playback order. Each row holds a label, a kind (`exchange`, `pause` or
`reply`), the first sample and the exclusive end sample. Start at zero,
use 16 kHz mono audio and include every sample exactly once.

```sh
python speech.py --intervals silero.onnx visit.wav > intervals.json
python check_pauses.py events.json intervals.json
```

A missed event retained zero samples. A partial event needs inspection
because padding at the end of a synthesized line can be silent. The pause
check ignores the first and last second of each 30-second pause. Check the
detector separately from the transcript. A retained “No” may still be
omitted, repeated or changed by the recognizer.

## Follow-up checks

After the 0.5 run, repeat the detector with `--threshold 0.25` and
`--threshold 0.1`. These are exploratory settings on the same recordings.
They do not change the accuracy targets. Compare the number of missing
replies and the number of pauses that retain audio in their interiors.

## Results on December 26, 2026

The whole-clip check from the [previous screen](results.md) does not suffice
for continuous visits. Keep this experiment outside the app.

We reused exchanges 000 through 010 from the same corpus. Piper generated
each isolated reply. Odd replies used the second voice and even replies the
first, counting from zero. Replies 1, 2, 5, 6 and 9 were quieter. Each visit
contained ten minutes without speech. Total duration was 11:58 in English
and 12:21 in Mexican Spanish. This is one synthetic recording per language
with deliberately long pauses. Nobody independently verified pronunciation.

| Unprompted Turbo with threshold 0.5 | English | Mexican Spanish |
| --- | ---: | ---: |
| Replies retained by detector | 8/10 | 10/10 |
| Replies transcribed as just “No” after splitting | 7/10 | 0/10 |
| Words timed inside pauses before splitting | 323 | 1,352 |
| Words timed inside pauses after splitting | 0 | 0 |

Count a line only if both timestamps fall inside the middle 28 seconds of
a pause. Count repetitions even for zero-duration lines. The whole-file
outputs repeated “No” in English and “No tomé otra pastilla” in Spanish.
These are counts of output words, not distinct utterances. Repeated lines
made it impossible to reliably match the original replies by timestamp.

In the split run, compare each reply interval with the single word “No”,
ignoring case and punctuation. The detector missed quiet English replies
5 and 9. Turbo rendered reply 3 as “Well”. Spanish outputs included “¡Ah!”
and “No sé”. All 11 exchanges per language had some output. The detector
removed up to 145 ms at the edges of some exchanges. We verified each
retained sample against the input and added its interval start to local
timestamps. None ran past the source interval. This checks the mapping,
not word alignment or the audibility of the omitted edges.

At 0.25, the detector still missed one English reply. At 0.1 it kept all
replies but extended 201 ms into one Spanish pause beyond the one-second
margin. Exact reply matches at 0.1 were 7/10 in English and 1/10 in Spanish.
Adding 600 ms of context on each side gave the same totals. These settings
were tried after seeing the misses. None solved the problem.

## Short prompt results

On MacBookPro18,3 with macOS 26.7.3, all 648 audio hashes matched the
[original screen](results.md). We ran the short prompt once on every clip
and rescored the two saved runs. No clips were excluded. The earlier
whole-clip gate kept every speech clip and rejected all non-speech clips.

| Short prompt | Word error | Pairs correct | Doses correct | Negations correct | Names correct |
| --- | ---: | ---: | ---: | ---: | ---: |
| English clear | 1.52% | 303/306 | 150/153 | 153/153 | 92/153 |
| English room | 2.71% | 303/306 | 151/153 | 152/153 | 74/153 |
| Spanish clear | 10.05% | 282/302 | 151/151 | 136/151 | 94/151 |
| Spanish room | 6.18% | 282/302 | 151/151 | 137/151 | 79/151 |

The next table counts correct spellings for the same six scripted names
and the remaining 34. Each cell shows no prompt / original list / short list.

| Input | Six selected names | Remaining names |
| --- | ---: | ---: |
| English clear | 10 / 21 / 19 of 24 | 78 / 88 / 73 of 129 |
| English room | 5 / 14 / 15 of 24 | 62 / 73 / 59 of 129 |
| Spanish clear | 16 / 19 / 20 of 23 | 76 / 91 / 74 of 128 |
| Spanish room | 16 / 18 / 19 of 23 | 63 / 81 / 60 of 128 |

The short list helped the six names compared with no prompt but hurt the
remaining names in all four groups. Reject the short prompt.

- It produced citalopram for escitalopram in Spanish clear 015, 079 and
  148 and room 079 and 148. Citalopram was absent from the short list.
- English clear 044 still gave 15 mg for scripted 50 mg. English room
  113 still added “20” to “I brought my notes”.
- Without the gate, ten minutes of non-speech generated 90 normalized
  words in English and 583 in Spanish. Nine of ten Spanish noise clips
  included metformina. Gating isolated clips reduced both totals to zero.

Next, independently check the synthesized replies and shared dose errors.
Test short replies with their preceding question before selecting a
segmentation strategy. Never infer a missing reply from the question.
