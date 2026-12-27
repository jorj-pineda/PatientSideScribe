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

## Pronunciation check

Piper 1.9.2 gave distinct phoneme sequences for fifty versus fifteen
and escitalopram versus citalopram. Both Mexican voices mapped “No” to
`nˈo`. This checks the input to speech synthesis, not the generated sound.

For each prior mismatch below, synthesize four versions of the first
sentence of the answer with the original voice and length scale 1.13.
Repeat with only the disputed word changed. Use 16 kHz mono audio.
Compare each new sentence to the best matching part of the saved exchange
with subsequence dynamic time warping. Use 25 ms Hann windows every 10 ms,
40 log spectral bands, cosine distance on cepstral coefficients 1–16 and
divide the path cost by the number of frames in the new sentence.

| Saved clip | Script | Alternative | Median cost, script / alternative |
| --- | --- | --- | ---: |
| English 044 | fifty | fifteen | 0.2594 / 0.2700 |
| Spanish 015 | escitalopram | citalopram | 0.2413 / 0.2344 |
| Spanish 079 | escitalopram | citalopram | 0.2503 / 0.2553 |
| Spanish 115 | escitalopram | citalopram | 0.2243 / 0.2300 |
| Spanish 148 | escitalopram | citalopram | 0.2872 / 0.2803 |

Lower costs indicate a closer match. As a control, compare each new
sentence against the remaining examples of both readings for that clip.
All 40 matched their own group by median cost with subsequence alignment.
Requiring full alignment gave 39 of 40.

The original English recording was closer to fifty even though Turbo
returned fifteen. Two Spanish recordings were closer to the alternative.
The differences are small. A same-voice comparison cannot establish what
a person hears or separate pronunciation from timing differences. Flag
these five clips for blind listening and keep them in all scores.
