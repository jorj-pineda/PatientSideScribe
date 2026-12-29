# Can disagreement identify Turbo errors?

Use the saved, unprompted [Turbo and Large-v3 transcripts](mac-full.md)
for both synthetic voice sets. Turbo remains the transcript under review.
Large-v3 provides a second reading. Neither output replaces the other.

## Protocol

Pair files by voice set, language, condition and clip ID. Compare the
two outputs before consulting the scripts. Use the existing word error
normalization for case, accents, punctuation, digits, mg and contractions.
Apply three fixed rules without fitting them to the results.

- **Whole exchange** flags any difference in the normalized word lists.
- **Dose window** compares the ordered windows around every occurrence
  of "milligrams" or "miligramos". Include five preceding words to cover
  a name and a multiword amount, and two following words for "of" or
  "de" plus a name. A missing window on only one side triggers an alert.
  Two empty lists agree.
- **Combined** flags a dose window difference or a [Line 50](uncertainty.md)
  alert from Turbo. This checks whether low confidence helps when both
  models agree.

Score one alert per clip. Use the same name and dose labels as the
uncertainty study. Count alerts on mismatches, matching fields and
non-medication controls separately. Inspect every dose mismatch and
tracked substitution. Count exchanges where both models miss a field
even if they miss it differently. Agreement on a wrong medication or
dose rules out treating agreement as verification.

## Results

**Keep Turbo as the single evaluation model for 0.1.** Even when both
models produced the same normalized exchange, 107 exchanges still had a
name or dose mismatch. Agreement cannot tell a patient what is safe to
skip. Keep the transcript warning, original words and accuracy targets.

I verified 1,456 audio hashes and paired both saved outputs against the
previous comparison on a MacBookPro18,3 running macOS 26.7.3. Each voice
set contributed 608 medication exchanges and 120 controls. The same
scripts recur across voices and conditions. These counts describe synthetic
clips, including repeated quiet controls. They do not estimate patient
error rates.

Each cell counts flagged clips in that column. The first two columns
partition the medication exchanges by how Turbo matched the script.
Dose or unit errors and substitutions are subsets of mismatches. A flag
anywhere in a clip counts, even when it points to an unrelated word.

| Rule | Mismatch / 551 | Both fields match / 665 | Dose or unit / 13 | Other tracked medicine / 6 | Controls / 240 |
|---|---:|---:|---:|---:|---:|
| Whole exchange | 444 | 162 | 12 | 3 | 57 |
| Dose window | 405 | 54 | 10 | 1 | 0 |
| Combined | 481 | 214 | 11 | 3 | 0 |
| Turbo Line 50 | 376 | 187 | 4 | 3 | 0 |
| Turbo Line 80 | 519 | 541 | 4 | 6 | 0 |
| Turbo Clip 50 | 426 | 278 | 11 | 5 | 111 |

Adding Line 50 to the dose window caught 76 more mismatches at the cost
of 160 additional alerts where both fields matched. The window alone
caught 232 of 270 English mismatches and 173 of 281 Spanish mismatches.
It flagged 16 of 342 matching English exchanges and 38 of 323 matching
Spanish exchanges.

## What the models missed together

Both models missed the exact name on 344 exchanges and the dose or unit
on four. Those counts include cases where the two wrong outputs differed.
Of 459 dose window alerts, Large-v3 alone matched both fields on 204,
Turbo alone on 36, and neither on 165. Both matched on the remaining 54.
Automatically choosing Large-v3 would introduce errors.

I checked all 13 dose or unit mismatches and six tracked substitutions
against the synthetic scripts.

- In Piper English clear044 both models rendered fifty milligrams as
  15 mg. Only Line 50 caught this among the two components of Combined.
- In macOS Spanish clear030 and clear110 neither model produced the
  expected unit. Turbo wrote "miliramos" or "milirramos" and Large-v3
  wrote "mil gramos". Both window lists were empty. Combined missed both.
- The window caught the other ten dose or unit mismatches. In macOS
  English room074 only Large-v3 got 40 mg right. In macOS Spanish room078
  the script said 80 mg and the outputs read "5.080" and "19.080".
  Unit errors also include Piper English room089, where Turbo kept the
  number but used singular "milligram".
- All six substitutions involved Spanish escitalopram. Five times both
  models wrote citalopram. The window flagged only macOS room079, where
  Turbo split the name into "es citalopram" and Large-v3 kept it intact.
  Whole exchange differences caught two additional cases through other
  words in the clip.

## Repeat the comparison

Pass normalized token lists and the existing Turbo Line 50 flag to this
function. Join the script labels only after computing the three flags.

```python
def flags(turbo, large, line50):
    def windows(words):
        return [
            words[max(0, i - 5):i + 3]
            for i, word in enumerate(words)
            if word in ("milligrams", "miligramos")
        ]

    different = windows(turbo) != windows(large)
    return turbo != large, different, different or line50
```
