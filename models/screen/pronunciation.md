# Medication names across synthetic voices and speaking rates

Does the [500-sentence adapter](safety-pilot.md) preserve the distinction
between escitalopram and citalopram when the same speaker says both?
Repeat the comparison for duloxetine and fluoxetine. Include carvedilol
and cetirizine as spelling checks on names withheld from training.

## Protocol

Use macOS Eddy, Flo and Reed in US English and Mexican Spanish. Eddy
appeared in the previous screen. Flo and Reed are new to this comparison.
Use each voice at 180 and 135 words per minute with the same scripts.
Use these six names in order in each language.

- English: escitalopram, citalopram, duloxetine, fluoxetine, carvedilol, cetirizine
- Mexican Spanish: escitalopram, citalopram, duloxetina, fluoxetina, carvedilol, cetirizina

In each voice and rate, change only the name within each frame.

- The card says NAME, fifteen milligrams.
- I did not write NAME, fifteen milligrams.
- La tarjeta dice NAME, quince miligramos.
- No escribí NAME, quince miligramos.

Add one ordinary control per voice and rate and independently rerun
Spanish room000 from the first pilot. Use the same input files for
original and adapted Turbo with the [greedy settings](README.md).
No prompting or correction. Check input hashes and retain all outputs.

For each paired contrast require both target spellings and no other
tracked medicine. Count a different tracked medicine separately from
a misspelling. Score the dose with unit and the negative cue in both
frames. Inspect any newly introduced errors. Report results by language,
voice, frame and rate. Slower synthesis changes the generated audio,
so this cannot establish the cause of a recognition error. This small
diagnostic cannot qualify either model for use.
