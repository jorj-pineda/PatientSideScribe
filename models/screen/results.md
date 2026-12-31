# Turbo screening on December 26, 2026

**Keep Turbo in evaluation.** The speech check rejected every isolated
non-speech clip. The vocabulary prompt improved medication spelling but
still produced substitutions and invented text. Neither change qualifies
Turbo for patient use under the [approved thresholds](README.md).

## Inputs and controls

On MacBookPro18,3 running macOS 26.7.3, we compared 648 saved Turbo outputs
with 648 fresh prompted outputs from the same whisper.cpp build and weights.
All input hashes matched. Each clip ran once per prompt setting. Every
speech clip passed the gate, so both gated variants retain exactly the
speech results below. No empty or repetitive output was excluded.

Piper 1.9.2 generated 153 English exchanges with Lessac and Ryan (26:27)
and 151 Mexican Spanish exchanges with Ald and Claude (31:32).
Each exchange included one medication, one dose, one interval
in days and one negated statement. Each language used 40 medication names.
The room variant adds simulated reflections and colored noise at 15 dB
signal-to-noise ratio. These short, repeated scripts do not measure
real-room performance. Pronunciation was not independently validated.

## Speech

Each cell gives **baseline / prompted**. Lower word error is better.
Pairs combines dose and interval. Negation uses a phrase match with a
check for added or dropped negative words. This proxy can miss paraphrases.

| Input | Word error | Pairs correct | Doses correct | Negations correct | Names correct |
| --- | ---: | ---: | ---: | ---: | ---: |
| English clear | 1.7% / 1.1% | 99.3% / 99.0% | 98.7% / 98.0% | 100.0% / 100.0% | 57.5% / 71.2% |
| English room | 2.5% / 1.8% | 99.7% / 99.0% | 99.3% / 98.0% | 100.0% / 100.0% | 43.8% / 56.9% |
| Spanish clear | 5.0% / 11.4% | 94.0% / 92.7% | 100.0% / 99.3% | 89.4% / 87.4% | 60.9% / 72.8% |
| Spanish room | 6.1% / 5.8% | 93.7% / 91.4% | 100.0% / 100.0% | 91.4% / 90.7% | 52.3% / 65.6% |

| Correct names | In prompt | Outside prompt |
| --- | ---: | ---: |
| English clear | 63 / 83 of 116 | 25 / 26 of 37 |
| English room | 46 / 68 of 116 | 21 / 19 of 37 |
| Spanish clear | 71 / 86 of 114 | 21 / 24 of 37 |
| Spanish room | 63 / 80 of 114 | 16 / 19 of 37 |

## Ten minutes without speech per language

Each language had ten 30-second silent clips and ten 30-second noise clips.
The limit is five invented words. Repeated words count every time.

| Language | Baseline | Gate only | Prompt only | Both |
| --- | ---: | ---: | ---: | ---: |
| English | 40 | 0 | 680 | 0 |
| Spanish | 20 | 0 | 613 | 0 |

## Failures to reproduce

- Spanish clear 148 and room 079 and 148 returned citalopram for
  escitalopram with the prompt. The unprompted run also did so on clear
  115. These counts cover exact spellings of the 46 tracked names only.
- Both settings returned 15 mg for the scripted 50 mg in English clear 044
  and added “20” to “I brought my notes” in English room 113.
- Spanish clear 144 repeated “en el caso de la consulta” with the prompt,
  losing the reply. The speech gate could not prevent this.

Next, test pauses within continuous synthetic visits, short negative replies
and quiet speech. Check the spoken medication names against the scripts
before attributing a shared mismatch to the recognizer.
