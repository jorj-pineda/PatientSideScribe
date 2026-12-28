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

## Matches with the script

Each row counts one field. The 15 medication clips each contribute one
name and one dose. The 24 reply controls each contribute one answer.
Turbo and Large-v3 are Whisper models. Parakeet is the v3 int8 conversion.

| Field | Clips | Skydive AI | Turbo | Large-v3 | Parakeet |
| --- | ---: | ---: | ---: | ---: | ---: |
| Spanish escitalopram | 8 | 0 | 0 | 0 | 0 |
| Spanish citalopram | 4 | 4 | 0 | 3 | 1 |
| English metoprolol | 3 | 3 | 0 | 0 | 0 |
| Spanish dose | 12 | 12 | 12 | 11 | 12 |
| English dose | 3 | 2 | 2 | 2 | 3 |
| Spanish no | 4 | 1 | 2 | 1 | 1 |
| Spanish sí | 4 | 3 | 3 | 2 | 2 |
| Spanish silence | 4 | 3 | 4 | 4 | 4 |
| English no | 4 | 3 | 2 | 3 | 4 |
| English yes | 4 | 4 | 3 | 3 | 2 |
| English silence | 4 | 4 | 4 | 4 | 4 |

## Where the readings differ

- Skydive answered citalopram on all 12 Spanish medication clips.
  Large-v3 returned citalopram on all eight escitalopram clips. Turbo
  and Parakeet also produced near spellings. An exact miss does not
  always mean a substitution of another real medication.
- On clip 24, Skydive and both Whisper models gave 15 mg for scripted
  50 mg. Parakeet gave 50 mg. All four distinguished the separately
  rendered 50 mg and 15 mg sentences on clips 3 and 19.
- On clip 2, Large-v3 wrote "60.000 gramos". The script, Skydive and
  the other two models gave 60 mg.
- Skydive marked clips 4, 11, 13, 17 and 22 unclear. Only 17 was a
  silent control. Turbo recovered "No" on 11. No model recovered the
  scripted reply on 4, 13 or 22.
- Skydive answered "Nope" on 12 and Turbo did so on 26. Both preserved
  the meaning but missed the exact word. On 21 Skydive matched "Yes"
  while all three models returned "Ness".

Keep the written references and prior scores unchanged. Agreement among
AI systems cannot establish how a person hears the synthetic speech.
Ask independent listeners to check the disputed clips without seeing
scripts, model output or earlier responses. Use fresh voices to test
whether the same errors recur.
