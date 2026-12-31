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
