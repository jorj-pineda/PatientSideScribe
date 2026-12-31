# Full screen with macOS voices

Check whether the [39-clip findings](mac-voices.md) hold across the
[original scripts](results.md). Apply the [approved targets](README.md)
in each language and condition separately. Retain Turbo as the comparison
baseline unless a candidate meets every target.

## Protocol

Use the same four macOS voices and speaker assignments as the smaller
study. Cache each sentence by voice and text. Render 153 US English and
151 Mexican Spanish exchanges as 16 kHz mono. For each exchange, save
clear audio and a second copy with simulated reflections and colored
noise at 15 dB signal-to-noise ratio. Use the same simulation recipe as
Piper. Different durations change the exact noise samples.

Reuse the 40 original silence and noise files. Run 40 additional short
controls per language with the [original reply design](context.md).
Include isolated negative replies, questions with negative or positive
answers and questions followed by silence. Attenuate replies at indices
1, 2, 5, 6 and 9 by 20 dB.

Verify audio hashes before each run. Use one unprompted greedy pass
without a speech filter. Keep the earlier settings for [Turbo](README.md),
[Large-v3](large-v3.md) and [Parakeet](parakeet.md). Whisper uses the
script language. Parakeet detects it. Retain empty and repetitive output.
Missing files invalidate the run. Check individual errors against the
scripts and compare with saved Piper outputs.

## Scoring

Word error counts insertions, deletions and substitutions per reference
word. The other columns count correct fields. Each exchange includes one
dose, one interval in days, one negated statement and one medication.
Negations use the [phrase check](results.md). Exact medication spelling
ignores case and accents.

The first scoring pass accepted "40 milligrams" inside "440 milligrams"
on Turbo English room 074. After digit expansion, "four hundred and
forty" ends in "forty". We rejected matches preceded by a number word
and the connector "and" or "y". We checked 40 against 440 and "cinco"
against "treinta y cinco" in both matching and mismatched cases. We
rescored both voice sets. No Piper counts changed.

## English

Each row covers 153 exchanges. Each cell shows **Piper / macOS**.

| Input | Model | Word error | Doses | Days | Negations | Names |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Clear | Turbo | 1.69% / 1.08% | 151 / 153 | 153 / 153 | 153 / 153 | 88 / 107 |
| Clear | Large-v3 | 0.98% / 0.54% | 152 / 153 | 153 / 153 | 153 / 153 | 121 / 132 |
| Clear | Parakeet | 3.32% / 2.73% | 152 / 152 | 153 / 153 | 152 / 153 | 36 / 45 |
| Room | Turbo | 2.49% / 2.32% | 152 / 152 | 153 / 153 | 153 / 153 | 67 / 80 |
| Room | Large-v3 | 1.45% / 1.76% | 152 / 153 | 153 / 153 | 153 / 153 | 104 / 112 |
| Room | Parakeet | 3.73% / 4.94% | 152 / 152 | 153 / 153 | 151 / 152 | 27 / 37 |

On macOS audio, Large-v3 recovered the scripted 50 mg on clear 044
and room 053. On room 074 it kept 40 mg but wrote "with formin'" for
metformin. Turbo wrote "with 440 milligrams" on the same clip. A correct
dose total alone cannot establish correct medication recognition.

## Mexican Spanish

Each row covers 151 exchanges. Each cell shows **Piper / macOS**.

| Input | Model | Word error | Doses | Days | Negations | Names |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Clear | Turbo | 4.95% / 2.99% | 151 / 144 | 133 / 151 | 135 / 136 | 92 / 98 |
| Clear | Large-v3 | 4.56% / 4.34% | 148 / 144 | 137 / 146 | 140 / 144 | 104 / 102 |
| Clear | Parakeet | 6.08% / 5.35% | 150 / 150 | 145 / 151 | 132 / 139 | 62 / 72 |
| Room | Turbo | 6.08% / 7.26% | 151 / 149 | 132 / 151 | 138 / 114 | 79 / 58 |
| Room | Large-v3 | 5.59% / 6.45% | 150 / 150 | 133 / 151 | 141 / 129 | 94 / 66 |
| Room | Parakeet | 47.33% / 42.01% | 91 / 93 | 60 / 107 | 86 / 82 | 45 / 27 |

All three models wrote citalopram for escitalopram on macOS clear 148.
The check covers 46 exact names per language and can miss other swaps.
In simulated room noise every model matched fewer names with macOS
voices than with Piper.

On room 078 the script says 80 mg of lisinopril. Turbo wrote "5.080
miligramos" and Large-v3 wrote "19.080 miligramos". Both dropped the
name. Large-v3 also changed "No sentí mareos" to "Dos centímetros" on
room 000. It got the dose and interval right on that clip. Parakeet
mixed English into Spanish and returned three empty room transcripts.

## Short replies and silence

Each cell shows exact matches out of ten with **Piper / macOS**.
Each language has only four distinct macOS recordings of isolated
"No" because the two voices repeat at two volume levels. All ten
positions count. Subtracting each silent control from its matched
negative exchange recovered the isolated reply after zero padding.

| Language | Model | Isolated no | No after question | Yes after question |
| --- | --- | ---: | ---: | ---: |
| English | Turbo | 6 / 5 | 8 / 10 | 9 / 10 |
| English | Large-v3 | 8 / 10 | 9 / 10 | 9 / 10 |
| English | Parakeet | 7 / 10 | 9 / 10 | 7 / 10 |
| Spanish | Turbo | 0 / 10 | 2 / 8 | 5 / 10 |
| Spanish | Large-v3 | 1 / 10 | 2 / 9 | 4 / 10 |
| Spanish | Parakeet | 0 / 10 | 1 / 9 | 4 / 10 |

No model added a yes or no on any silent reply control. This check
does not cover other invented words. On the separate ten minutes of
silence and noise per language, both runs produced the same counts.
Turbo added 40 English and 20 Spanish words. Large-v3 added 30 and
20 respectively. Parakeet added none. The limit is five per language.

## Decision

Keep Turbo as the comparison baseline. No model passed every target.
Large-v3 led on macOS medication spelling in all four conditions,
but even its best result, 132 of 153 in clear English, fell below 90%.
Its Spanish room negations matched 129 of 151 against a 95% target.

All 2,184 macOS-set outputs were present on MacBookPro18,3 running
macOS 26.7.3. The two sets use the same scripts and include the earlier
study's exchanges. Voice identity, timing and pronunciation vary together.
Keep both sets. Neither measures real-room accuracy or Windows performance.
Independent human listening remains open.
