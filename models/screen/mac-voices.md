# Does changing synthetic voices change recognition?

Repeat the 39 scripts from the [Skydive study](skydive.md) with local
macOS speech synthesis. Compare each recognizer with its own Piper
outputs. The earlier Skydive AI responses apply only to Piper audio.
Neither set has independent human listening results.

## Method

Use the default rate of `say` on MacBookPro18,3 running macOS 26.7.3.
Map the original US English voice slots to Samantha and US English Eddy.
Map the Mexican Spanish slots to Paulina and Mexican Spanish Eddy.
Keep speaker assignments and scripts, including the ten sentences
that contrast two names or doses. Resample mono audio to 16 kHz.

For the five full exchanges, insert 3,000 silent samples after each
sentence and scale each file to a peak of 0.85. For short replies, use
half a second of silence before and after the answer. Keep the original
quiet replies at one tenth amplitude. Replace the negative answer with
equal-length silence on each silent control.

Run [Turbo](README.md), [full Large-v3](large-v3.md) and
[Parakeet](parakeet.md) once per clip with their earlier settings.
Keep all results and use the same exact name, dose with unit and
[reply checks](answers.py). Count silent controls separately. No
model selection or target changes follow from this small set.

## Results

Changing voices improved exact matches on these scripts. Every recognizer
still substituted citalopram for escitalopram on clips 1 and 16. Those
clips share the same medication sentence from Spanish exchange 148.

Each cell gives the number correct with **Piper / macOS**.

| Field | Clips | Turbo | Large-v3 | Parakeet |
| --- | ---: | ---: | ---: | ---: |
| Spanish escitalopram | 8 | 0 / 1 | 0 / 5 | 0 / 1 |
| Spanish citalopram | 4 | 0 / 4 | 3 / 4 | 1 / 4 |
| English metoprolol | 3 | 0 / 3 | 0 / 3 | 0 / 1 |
| Spanish dose | 12 | 12 / 12 | 11 / 12 | 12 / 12 |
| English dose | 3 | 2 / 3 | 2 / 3 | 3 / 3 |
| Spanish no | 4 | 2 / 3 | 1 / 3 | 1 / 4 |
| Spanish sí | 4 | 3 / 4 | 2 / 4 | 2 / 4 |
| English no | 4 | 2 / 4 | 3 / 4 | 4 / 4 |
| English yes | 4 | 3 / 4 | 3 / 4 | 2 / 4 |
| No yes or no on silent controls | 8 | 8 / 8 | 8 / 8 | 8 / 8 |

Both Whisper models recovered 50 mg on clip 24. Large-v3 recovered
60 mg on clip 2. Only Parakeet captured the quiet Spanish "No" on clip 4
with macOS voices. Its success does not resolve the earlier Piper replay.

All 39 WAVs were distinct. Each negative reply differed from its matched
silent control only in the reply interval. All 117 new outputs were present.
Silent controls check for answer words only. For example, both Whisper
models changed "¿Trajo el diario?" to "trabajo del diario" on clip 18.

These examples cover three medication names and repeat some sentences.
Voice identity, timing and pronunciation changed together. Keep both
sets for regression checks. Test more names and voices before drawing
conclusions about the recognizers. Human listening remains open.
