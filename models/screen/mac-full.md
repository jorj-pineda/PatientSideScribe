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
