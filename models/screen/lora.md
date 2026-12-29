# Local Turbo adapter feasibility pilot

Can this Mac train a small bilingual adapter and export a single model
that the pinned whisper.cpp CLI can read? Keep the catalog unchanged.

## Protocol

Train on 24 new synthetic sentences, twelve per language. Use Piper
LJSpeech for English and Ald for Mexican Spanish. Use ten medication
sentences and two ordinary sentences in each language. Include only the
even-indexed medicines among scripts 000 through 019. Keep every test
sentence and all macOS voices out of training.

Freeze Turbo. Add rank-eight low-rank updates to the query and value
projections of self-attention and cross-attention in all four decoder
blocks. Cache frozen encoder outputs. Run two shuffled passes with one
sentence per step, AdamW at 0.0003, scale one and seed 42. Measure
training time and memory. Merge the updates into a separate GGML file.
Verify the original hash and check that only the intended matrices change.

Compare both files on the same original macOS synthetic clips in each
language. Use scripts 000 through 019 in clear and simulated room audio,
20 quiet controls and the first five positive and five negative question
exchanges. Follow the [greedy settings and approved targets](README.md).
Retain all outputs. Missing pairs invalidate the comparison. Report
seen and unseen names separately. Check short replies, invented words,
numbers, negations and other tracked medicines. A successful export
does not qualify a model for use. These scripts have been used in prior
experiments, so this is a regression screen only.
