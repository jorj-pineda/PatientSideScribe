# AI listening validation through Skydive

Skydive provided AI listening responses to 39 synthetic clips in set
`pss-91237`. Human listening remains open. The page hid the scripts.
The selected examples include known failures and repeated voices, so
these counts cannot estimate accuracy on new visits.

We matched all 39 embedded WAVs to the saved audio byte for byte in
presentation order. Five clips came from the original clear exchanges.
Ten were [paired renderings](context.md) of the medication sentence.
The remaining 24 paired questions with a positive reply, a negative
reply or silence. We reused the 29 existing outputs per model and ran
the ten renderings locally with the same greedy settings as
[Turbo](results.md), [Large-v3](large-v3.md) and [Parakeet](parakeet.md).

Compare each response with the script. Check medication spelling and
dose with unit separately. Ignore case, punctuation and accents and
expand digits and mg. For replies use the [final word rule](answers.py).
On silent controls, check for an explicit silence response from Skydive
and the absence of yes or no from recognizers. This narrow check misses
other invented words. Keep unclear responses in the denominator.

## Clip 4

Skydive first answered "No". After a suggestion of silence and a request
to listen again, the final answer was **unclear**. The replay was influenced
by feedback. The script calls for "No". Subtracting the matching Spanish
silent control from question 5 reproduced the isolated reply waveform
exactly after zero padding. The signal was present. Its intelligibility
remains uncertain. None of the three recognizers returned "No".
