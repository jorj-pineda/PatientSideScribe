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

## Reproduction

On MacBookPro18,3 running macOS 26.7.3, render each sentence with
`say -v "$voice" -r "$rate" -o clip.aiff "$text"`. Use the English (US)
or Spanish (Mexico) variant of each voice. The ordinary controls are
"The green notebook is on the table." and "La libreta verde está en
la mesa." Resample to mono 16 kHz with SciPy resample_poly, scale the
peak to 0.85 and write signed 16-bit PCM. All 156 files had distinct
hashes. All 78 slower renders were longer than their faster counterparts.

Use the original pinned Turbo and the merged file identified by the
[adapter checksum](safety-pilot.md). Match whole normalized words from
the 46-name list for each language. A name counts only if the target
appears without another tracked medicine. For the dose, require 15 with
the unit and no extra number words. Check the expected negative cue
and inspect changes. A cue alone cannot prove the sentence kept its
meaning. Score room000 separately at its scripted 250 mg.

## Results

**Keep the adapter experimental.** It improved names in both languages
but introduced three additional substitutions between escitalopram and
citalopram. Slower speech did not reliably prevent these errors.
All 157 inputs per model returned outputs. The 144 medication clips
were chosen for difficulty and do not estimate general accuracy.

Each cell shows original / adapted. A pair counts when the same voice,
rate and frame yield both correct names on the two different recordings.

| Contrast | English pairs / 12 | Mexican Spanish pairs / 12 |
|---|---|---|
| Escitalopram and citalopram | 0 / 10 | 0 / 5 |
| Duloxetine and fluoxetine | 8 / 12 | 0 / 6 |

On Spanish escitalopram clips, the original returned citalopram five
times and the adapter seven times. The adapter spelled escitalopram
correctly on the other five. It recognized all 12 actual Spanish
citalopram clips. In English, the adapter wrote escitalopram for
citalopram once, with Eddy at 180 in the card frame. The original also
missed that name but did not produce another tracked drug. These were
the only tracked substitutions across both languages.

### Exact names by condition

Rows within each grouping describe the same clips. The card and negative
frames differ in wording as well as polarity. All 144 negative cue checks
passed for each model, including expected absence in the card frame.

| Group | Clips per language | English | Mexican Spanish |
|---|---:|---|---|
| Overall | 72 | 28 / 46 | 16 / 34 |
| Eddy | 24 | 12 / 15 | 6 / 12 |
| Flo | 24 | 3 / 16 | 4 / 11 |
| Reed | 24 | 13 / 15 | 6 / 11 |
| 180 words per minute | 36 | 13 / 22 | 6 / 17 |
| 135 words per minute | 36 | 15 / 24 | 10 / 17 |
| Card | 36 | 12 / 23 | 11 / 19 |
| Negative | 36 | 16 / 23 | 5 / 15 |

The adapter gained 20 English spellings and lost two. It gained 22
Spanish spellings and lost four. Four losses were carvedilol and two
were duloxetina. The adapter missed carvedilol on all 24 clips across
both languages and recognized cetirizine or cetirizina only once.
Slowing the adapted input fixed two English spellings and lost none.
It fixed two Spanish spellings and lost two.

### Dose and control checks

Both models matched all 72 English doses. Spanish matches rose from
51 to 54 of 72. The adapter matched all 36 card doses and only 18 of
36 negative-frame doses. For example, Eddy at 180 produced "quince
mil gramos" in the adapted transcript instead of "quince miligramos".
All 18 remaining Spanish failures were also failures in the original.

Both models retained 250 mg on Spanish room000. Neither introduced
a tracked drug or number on the 12 ordinary controls. Both misspelled
"libreta" on one Spanish control. No training or changes to the model
catalog were part of this test.

Before attributing substitutions to the recognizer, have bilingual
listeners identify the paired synthetic names without seeing the script
or transcripts. The voices may pronounce different names similarly.
