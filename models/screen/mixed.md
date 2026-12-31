# Turbo on two voices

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
