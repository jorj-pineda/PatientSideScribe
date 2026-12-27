# Question context and unprompted beam search

Use the [same acceptance rules](README.md) in English and Mexican Spanish.
This screening study changes no patient output. Keep all examples, even if
the synthetic voice sounds wrong. Treat a missing output as a failed run.

## Questions and replies

Reuse the ten original “No” waveforms per language from the [pause
study](pauses.md), including the quiet ones. Compare each reply alone
with the identical samples after a synthetic question from the other
voice. Use a half-second gap and equal trailing silence. Also run the
question with an equal duration of silence instead of the reply and with
a positive reply at the same gain. Use unprompted greedy Turbo.

Count a reply only when the final word is the expected answer and
the opposite answer does not appear. Ignore case, accents and punctuation.
The questions contain neither answer. Count an answer on a silent control
as invented. Do not infer a missing reply. Check Piper pronunciation
and inspect failures independently of the accuracy totals.

## Decoding

Compare unprompted Turbo beam width three with the saved greedy baseline.
Verify all 648 input hashes. Keep explicit language, translation off,
temperature fallback off and the same model, audio and scoring rules.
Check substitutions, inventions and repeated words, including silence.
Do not promote a configuration unless it passes every target.
