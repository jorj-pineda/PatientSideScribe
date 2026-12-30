# Turbo against the approved targets

**Turbo does not meet the [approved targets](README.md) in either language.** This page
collects the published counts and lists what nobody has tested. It adds no new runs and
changes no target. Jorge has not chosen the model for 0.1.

Step 4 of the [roadmap](../../roadmap.md#step-4-make-transcripts-dependable) asks for this
review. It stays open until the gaps below are closed.

## Scores

These are unprompted, greedy runs without a speech filter, as the app decodes. They come from
the [full comparison](mac-full.md) and the [first screen](results.md). Each cell shows **Piper / macOS**
voices. **Bold** misses the target.

| Check | English clear | English room | Spanish clear | Spanish room |
| --- | ---: | ---: | ---: | ---: |
| Word error | 1.7% / 1.1% | 2.5% / 2.3% | 5.0% / 3.0% | 6.1% / 7.3% |
| Doses with unit | 98.7% / 100% | 99.3% / 99.3% | 100% / **95.4%** | 100% / 98.7% |
| Intervals in days | 100% / 100% | 100% / 100% | **88.1%** / 100% | **87.4%** / 100% |
| Negations | 100% / 100% | 100% / 100% | **89.4%** / **90.1%** | **91.4%** / **75.5%** |
| Medication names | **57.5%** / **69.9%** | **43.8%** / **52.3%** | **60.9%** / **64.9%** | **52.3%** / **38.4%** |

English rows have 153 exchanges for each voice set and Spanish rows have 151. The negation
check matches phrases, so it can count a correct paraphrase as a miss.

| Invented text over ten minutes of silence and noise | Words | Limit |
| --- | ---: | ---: |
| English | **40** | 5 |
| Spanish | **20** | 5 |

## Known errors

- **Another medicine.** Turbo wrote citalopram for Spanish escitalopram, in both voice sets.
  The target allows no substitutions.
- **A wrong amount.** It wrote 15 mg for 50 mg and 440 mg for 40 mg in English, and
  “5.080 miligramos” for 80 mg in Spanish. It also garbled the Spanish unit,
  as in [“miliramos”](disagreement.md).
- **An added number.** It wrote “20” before “notes” in one English exchange.
- **Repeated text over long pauses.** In two [synthetic visits](pauses.md) with ten minutes of
  pauses each, it wrote 323 English and 1,352 Spanish words inside the pauses. The app has no speech
  filter, so patients can see this too.
- **Lost short replies.** It got a lone “No” right in 6 of 10 English and 0 of 10 Spanish Piper clips.
  With macOS voices it got 5 and 10 of 10.
- **Translation.** With English chosen, it [translated a Spanish clip](../README.md#test-transcription).

Prompts, beam search, noise reduction, confidence flags, a second model, and a small adapter did
not fix these. The [study list](README.md) links each result. The app shows a warning beside
every transcript and never corrects the text.

## What is not tested

| Roadmap asks for | Status |
| --- | --- |
| English and Mexican Spanish | Tested with synthetic voices only |
| Mixed English and Spanish in one visit | No scored test. One app test checks times and gaps on two short clips. |
| Noise | Simulated reflections and colored noise at 15 dB only |
| Overlapping voices | Not tested |
| Numbers, medication names, and negations | Tested. See the misses above. |
| Text invented over silence | Tested. Both languages miss the target. |
| Visits recorded by the app across a room, on both test computers | Not recorded yet |
| Time and peak memory for an hour of audio on an 8 GB computer | Not measured |
| Automatic language detection | Accuracy not scored |
| Independent listening to the synthetic voices | Open |

The scores come from the whisper.cpp command line with Metal on one MacBook Pro with 16 GB.
The app uses the same weights and decoding settings, but another whisper.cpp version, the processor
instead of Metal, and windows of at most 30 seconds cut at quiet moments. Nobody has scored
the app itself on this set, or anything on Windows.
