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

## Training and export

The pilot ran on MacBookPro18,3 with 16 GB of unified memory and macOS
26.7.3. Python 3.12, openai-whisper 20250625 and PyTorch 2.16.0 loaded
the pinned Turbo GGML tensors into the matching Whisper architecture.
The pilot used the existing conversion directly, avoiding differences
between separate base checkpoints.

Piper 1.9.2 generated 53.34 seconds of speech. For each language, take
the ten selected names in order and cycle twice through these templates.
The final two lines are ordinary speech controls for training.

| English | Mexican Spanish |
|---|---|
| My notebook mentions {}. | Mi libreta menciona {}. |
| I did not bring {} today. | Hoy no traje {}. |
| Please spell {} again. | ¿Cómo se escribe {}? |
| We talked about {} yesterday. | Ayer hablamos de {}. |
| The card reads {} five milligrams. | La tarjeta dice {} cinco miligramos. |
| The door is open. | La puerta está abierta. |
| I was not late today. | Hoy no llegué tarde. |

The frozen encoder ran on Metal with 128 mel bins. The decoder trained
on the CPU with four threads. Each update used the language, transcription
and no-timestamps prefix and predicted the sentence and end token.
Only 327,680 parameters received gradients. The first factor used the
default PyTorch linear initialization and the second started at zero.
The optimizer used default AdamW settings apart from the learning rate.
Gradient norm was clipped at one.

One run took 74.65 seconds including process startup, loading, feature
extraction, training loss checks and export. The 48 optimizer steps took
6.70 seconds with cached features. The macOS time utility reported a
4.37 GiB peak process footprint and 3.71 GiB maximum resident size.
These measures overlap. They do not establish total system memory needs
or performance on an 8 GB computer. Other build and inference work ran
concurrently. Mean training loss per sentence fell from 0.606 to 0.175.
Only the held-out transcripts below measure recognition.

For each of 16 projections, add the product of its two learned factors
to the original weight in float32 and cast back to float16. Write the
result at the same tensor offset in a copy. I reloaded the saved adapter
and checked each merged matrix and every unchanged byte. The original
still matched the catalog. The local experimental file was 1,624,555,275
bytes with SHA-256
`22ab304e149aa055c31b495280b52ae3bd401c625fea2021d3fb38acd9d33b05`.
No model or training audio is included in this repository.

## Held-out results

**Local training and export worked. Reject this adapter for patient
use.** It fixed five medication spellings but changed a correct dose.
All 140 fresh baseline transcripts matched the saved Turbo text after
collapsing whitespace. Both models returned all outputs.

Each cell shows original / adapted. Each row contains 20 exchanges,
ten with medication names used in training and ten with names withheld.
The last three count columns cover all 20. Negation uses phrase matching.

| Language | Audio | Seen names | Unseen names | Dose with unit | Days | Negation | Word error % |
|---|---|---:|---:|---:|---:|---:|---:|
| English | Clear | 6 / 8 | 8 / 8 | 20 / 20 | 20 / 20 | 20 / 20 | 1.00 / 0.67 |
| English | Room | 4 / 4 | 7 / 7 | 20 / 20 | 20 / 20 | 20 / 20 | 1.84 / 1.67 |
| Mexican Spanish | Clear | 7 / 8 | 6 / 6 | 19 / 20 | 20 / 20 | 19 / 19 | 2.45 / 2.26 |
| Mexican Spanish | Room | 4 / 5 | 4 / 5 | 20 / 19 | 20 / 20 | 16 / 16 | 6.42 / 6.42 |

Four gains involved names used in training. Only tramadol in Spanish
room013 improved among withheld names. Neither model produced another
exact name from the 46 tracked medicines. The sample is too small to
establish generalization.

The aggregate dose score stayed at 79 of 80, masking two changes.
In Spanish clear018 the adapter restored "miligramos" for "miliramos".
In Spanish room000 it wrote 150 mg of metoprolol where the script and
baseline said 250 mg. Separate CLI reruns reproduced both room000
transcripts byte for byte.

Both models matched the final answer in all 20 short reply controls.
Both produced 40 English and 20 Spanish words on ten minutes of silence
and noise per language, above the five-word limit. Neither produced an
exact tracked medicine on these controls.

Before scaling training, test matched sentences that vary only the
number, unit or negation. Reserve fresh scripts and speakers for the
next comparison and keep this dose regression as a separate check.
