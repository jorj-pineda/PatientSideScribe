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
