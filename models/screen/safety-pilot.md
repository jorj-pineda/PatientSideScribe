# Larger bilingual Turbo adapter pilot

Test whether matched positive and negative examples and contrasting
amounts improve recognition without repeating the [first adapter's
250 mg error](lora.md). Start again from the pinned original Turbo.

## Fixed design

Use 250 new Piper sentences per language. Each of 20 names appears
with five amounts in both positive and negative statements. Include
citalopram and escitalopram. The other 50 sentences per language cover
ordinary objects and contain no medicines. Keep LJSpeech and Ald for
training only. Use the same rank-eight decoder adapters, seed and
optimizer as the first pilot. Limit exposure to one shuffled pass
at 0.0001 because the number of examples increased. Cache encoder
outputs in half precision and restore float32 for the decoder.

Reserve the macOS voices for evaluation. For each language, use ten
new sets of four sentences. Vary only the amount and polarity within
a set, using one voice throughout. Six names occur in training and four
are withheld. Add ten new ordinary controls per language. Compare
original and adapted Turbo on these 100 clips and the previous 140
clips. Keep the old tests separate. Reuse only verified original outputs.
Keep the same [greedy settings and targets](README.md). Missing outputs
invalidate the comparison. Retain empty and repetitive results.

Check names, dose with unit, polarity and all three together. Count a
set as correct only if all four clips match all three fields. Check
ordinary speech for invented medication names and numbers. Inspect
new errors in either direction. A new dose or polarity error blocks
adoption even if aggregate spelling improves. This is a pilot only.

## Reproduction notes

Use the environment and merge procedure in the [first pilot](lora.md).
The 500 unique mono 16 kHz waveforms total 1,590.6 seconds. For each
language, take names from the first 40 reference scripts at zero-based
indices 0, 2, 4, 6, 8, 10, 12, 14, 15, 16, 18, 20, 22, 24, 27, 29, 31,
32 and 35, then append citalopram.

Use these five stems in order with every name. Insert "do not" after
"I" or "no" before the Spanish verb for the negative version.

| English | Mexican Spanish |
|---|---|
| I write down | Anoté |
| I mention | Mencioné |
| I see | Vi |
| I remember | Recordé |
| I recognize | Reconocí |

Append the name, a comma and the amount in words with the unit. Select
from 15, 50, 150, 250 and 20 mg by adding the zero-based stem and name
positions modulo five. Also pair each stem with five ordinary objects
without doses, in both polarities. Use Piper 1.9.2 with default synthesis
settings. Resample and peak normalize to 0.85. Shuffle both languages
together. The new learning rate and pass count mean this experiment
cannot isolate the effect of dataset size alone.

For the fresh evaluation, alternate Samantha and Eddy in US English,
Paulina and Eddy in Mexican Spanish. Use names at indices 0, 15, 27,
32, 14, then citalopram, then 1, 3, 9 and 36. Alternate 15 versus 50 mg
and 150 versus 250 mg across groups. Each speaker keeps the same dose
pair across groups, so the effect of voice cannot be separated from the
effect of dose pair. Use these frames with and without the negative.

- Yesterday I copied the entry for / Yesterday I did not copy the entry for
- Ayer copié la nota de / Ayer no copié la nota de

Check the exact normalized name and absence of other tracked medicines.
Require the number and unit together and reject additional number words.
Check the negative cue against the expected polarity. This is a word
check and can miss changes in meaning. Count a group only if all four
transcripts pass. Ordinary controls use "She found" and "Ella encontró"
with their negative forms and five new objects per language. These short
synthetic clips do not establish clinical accuracy.

## Results

**Keep this adapter experimental.** It preserved 250 mg on the prior
regression clip and improved exact spelling overall. Both models still
wrote citalopram for escitalopram in all four fresh Spanish examples.
The adapted model also lost three correct spellings of carvedilol,
a withheld name. It missed the approved spelling and quiet audio limits.

### New sentences

Each cell shows original Turbo / adapted Turbo. The first two columns
after language divide the 40 medication sentences by training exposure.
A complete group requires the name, amount with unit and polarity to
match across both amounts and both polarities.

| Language | Seen / 24 | Withheld / 16 | Dose / 40 | Polarity / 40 | All fields / 40 | Complete groups / 10 | Word error % |
|---|---|---|---|---|---|---|---|
| English | 16 / 20 | 10 / 8 | 40 / 40 | 40 / 40 | 26 / 28 | 6 / 7 | 4.35 / 3.04 |
| Mexican Spanish | 16 / 18 | 5 / 8 | 37 / 40 | 40 / 40 | 19 / 26 | 4 / 6 | 7.22 / 5.00 |

English gained four names and lost two. Spanish gained six and lost
one. The three Spanish dose gains were spelling fixes for the unit.
Neither model introduced another tracked drug outside the four Spanish
substitutions. Both transcribed all 20 ordinary controls without a
normalized word error. The four substitutions share a voice and frame.
They do not represent four independent speakers.

### Previous pilot clips

These counts cover 20 exchanges per row, separate from the new sentences.
The original scores use 139 saved outputs checked against the earlier
transcripts and one fresh decode of Spanish room000. All 240 paired
outputs were present. All appointment intervals matched in both runs.

| Language | Audio | Names | Dose | Negation phrase | Word error % |
|---|---|---|---|---|---|
| English | Clear | 14 / 15 | 20 / 20 | 20 / 20 | 1.00 / 0.83 |
| English | Room | 11 / 14 | 20 / 20 | 20 / 20 | 1.84 / 1.67 |
| Mexican Spanish | Clear | 13 / 16 | 19 / 20 | 19 / 19 | 2.45 / 1.89 |
| Mexican Spanish | Room | 8 / 11 | 20 / 20 | 16 / 16 | 6.42 / 7.92 |

Spanish room000 retained the scripted 250 mg of metoprolol, which the
first pilot changed to 150 mg. The unit in clear018 improved again.
Spanish room009 lost duloxetina. Spanish room015 gained escitalopram,
illustrating why one correct example cannot resolve the substitutions
in the new set. Neither model produced another tracked name here.

Both matched all 20 final yes or no replies. Both produced 40 English
words and 20 Spanish words over ten minutes of silence and noise per
language. The limit is five.

### Local run

On MacBookPro18,3 with 16 GB of memory and macOS 26.7.3, the training
process took 729.36 seconds including loading, feature caching, loss
checks and export. The 500 optimizer steps took 50.49 seconds. Peak
process footprint was 6.01 GiB. Mean training loss fell from 0.602 to
0.043. This was one run alongside other work, not an isolated speed
benchmark or an 8 GB hardware check.

The pinned CLI decoded the merged file. I checked all 16 changed
matrices against the saved adapter, compared the remaining bytes with
the original and verified the original catalog checksum. The experimental
file has SHA-256
`52aa9d798b4afc544825caac7ef481af4df8eae7c06e3767a755af1e28a3606d`.
The catalog and app remain unchanged.
