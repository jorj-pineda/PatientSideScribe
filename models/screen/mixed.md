# Turbo on two voices

**Keep Turbo under evaluation.** When English and Mexican Spanish voices
took turns, Turbo spelled 21 of 48 medication names correctly. When the
same voices overlapped, it got 5 of 48. Only one overlapping bilingual
pair retained both names. The recording remains essential for verification.

## Results

Both passes completed all 96 files. All 96 transcript pairs matched byte for
byte despite changing the file order. The [counts and mix hashes](mixed-counts.csv)
include each file once. In the 48 overlap files, both sources exceeded
−40 dBFS RMS simultaneously for 0.74 to 1.30 seconds in 20 ms frames.

Each row covers 12 pairs, 24 expected medication names, 24 expected doses
and 12 negative phrases. Word errors are edits divided by reference words.
The second word column gives credit for either sentence order in overlap.
All other columns count matches.

| First and second | Timing | Word edits | Either order | Names | Both names | Dose + unit | Negative phrase |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| English, Spanish | Turns | 47/144 | | 10 | 1 | 19 | 4 |
| English, Spanish | Overlap | 212/144 | 212/144 | 1 | 0 | 6 | 5 |
| Spanish, English | Turns | 41/144 | | 11 | 1 | 11 | 9 |
| Spanish, English | Overlap | 92/144 | 89/144 | 4 | 1 | 10 | 2 |
| English, English | Turns | 16/156 | | 13 | 1 | 24 | 12 |
| English, English | Overlap | 49/156 | 49/156 | 6 | 0 | 17 | 10 |
| Spanish, Spanish | Turns | 21/132 | | 10 | 0 | 22 | 10 |
| Spanish, Spanish | Overlap | 73/132 | 73/132 | 2 | 0 | 9 | 5 |

Bilingual word error rose from 30.6% to 105.6% (104.5% allowing either
order). Insertions can push the rate above 100%. In file 023, Turbo repeated
“Let her hit an Instagram” 26 times, accounting for much of the increase.
The main table retains that pair. As a sensitivity check, removing both
022 and 023 gives 88/275 edits (32.0%) versus 166/275 (60.4%) allowing
either order. Even with that allowance, 22 of 24 bilingual pairs had more
errors under overlap, one tied and one improved.

Same-language word error rose from 12.8% to 42.4%. Overlap made recognition
harder even without switching languages. The sample reuses 48 source clips
and two sentence frames per language. It cannot predict error rates in
natural conversations or isolate the effect of a particular voice or speed.

## What went wrong

- File 011 introduced “20 milligrams” where both scripts said 15.
- File 024 changed Spanish escitalopram to citalopram even with separate turns.
- File 012 retained only the Spanish line and lost the English negative statement.

The scorer expands “didn’t” to “did not” before matching. A missed phrase can mean an omission, a paraphrase or a spelling error.
A matched phrase can still accompany a wrong drug. The dose check treats
15, fifteen and quince as equivalent, and accepts mg, milligrams and
miligramos. It rejects misspelled units. It cannot check dose changes
because all scripts use the same amount.

## Protocol

Use pinned Turbo in automatic language mode. Match every overlapping pair to
the same two recordings in sequence. Run all 96 files twice in shuffled order
with greedy decoding, no prompt, translation, or fallback. Report both runs if
they differ. Keep empty results and reject incomplete runs. This is a stress
test. Keep the [approved targets](README.md) unchanged. No result here alone
qualifies the model for release.

Use the [pronunciation set](pronunciation.md). Each order (English then
Mexican Spanish, the reverse, two English, two Spanish) has 12 pairs. Each
pair has distinct voices, different medicines, one positive and one negative
sentence, and two mentions of 15 milligrams. Halve each signal before mixing.
Start the second file 250 ms after the first ends or halfway through the first
file. Offsets include the original leading and trailing quiet.

- Count word edits over all reference words, ignoring case, accents and
  punctuation. Normalize 15 and mg in both languages. For overlap also report
  the lower edit count of the two possible whole-sentence orders.
- Count exact medication tokens and complete number-unit mentions, capped
  at two per pair. Count pairs with both names. Count the exact negative
  phrase “I did not write” or “No escribí” in the expected language.
  These checks cannot establish who said what or which drug a dose belongs to.
- Use the same-language pairs to check whether a loss also occurs without a
  language switch. Report mixed results in both directions.

## Reproduce

On MacBookPro18,3 with macOS 26.7.3, use the Metal release CLI at the
[screen revision](README.md#compare-one-synthetic-clip). This runs outside
the app. The app uses a different whisper.cpp version and CPU inference.
Use Python 3.10 or newer on a little-endian machine. Copy the two JSON
manifests in [mixed-inputs](mixed-inputs) to a new private directory.
Place the 48 matching synthetic WAVs there, named by key. The manifests
record the scripts, voices, rates and file hashes from the
[pronunciation study](pronunciation.md#reproduction).

```sh
python3 models/screen/test_mixed.py
python3 models/screen/mixed.py /path/to/whisper-cli /path/to/ggml-large-v3-turbo.bin /path/to/voices /new/output
python3 models/screen/score_mixed.py /new/output > /new/output/rows.csv
```

The runner checks the model and input hashes, creates a fresh output folder,
and sends only numbered WAVs to the recognizer. Each pass writes a separate
log and one text file per clip. The scorer checks the mix hashes and pair
order, then writes per-file results with text to the local CSV and totals to
standard error. Use the second pass as a repeatability check. It adds no
new voices or scripts.
