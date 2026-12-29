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
