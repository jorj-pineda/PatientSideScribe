# Spanish medical Whisper on both synthetic voice sets

Test whether a Spanish medical fine-tune improves medication recognition
without missing the [approved targets](README.md). Compare with Turbo
and the unmodified Large-v3 on the [same scripts](mac-full.md). Keep
English separate as an out-of-language stress test. The publisher
lists Spanish only. This checkpoint cannot establish bilingual support.

## Model and conversion

The [Jbautistas model card](https://huggingface.co/Jbautistas/whisper-large-v3-lora-medical-TTS-aug/tree/79e2906e8ce4d9cc753acc75fcfe179f30f69bef)
lists Apache-2.0 and describes LoRA training on Spanish medical speech.
The study distributes no weights and adds no app dependency.

| File | SHA-256 |
| --- | --- |
| Source model.safetensors, 1622844184 bytes | `1e6ad4d354df321a61d216346cc855fecf7ce757bc12f66136c2271ffdd2c999` |
| Local GGML conversion | `ae42ccb5a071f1d3502bf121b90bffe8b6c9d62d92a1897fd972caf41e632f83` |

Use the verified [Large-v3](large-v3.md) header, mel filters, vocabulary
and tensor layout. Check all 50,257 vocabulary entries against the
checkpoint. Map Hugging Face names using the whisper.cpp converter.
For each of the 512 row-major int8 matrices, multiply each row by its
SCB scale and divide by 127. Check that each row's absolute maximum
recovers its scale before casting. Replace all 1,259 tensors with the
medical weights in the corresponding GGML storage types. This checks
structure and scales. Numerical parity with native bitsandbytes
inference remains unverified.

## Protocol

Run each set once with the original Metal build and greedy settings,
explicit language, no prompt, no speech gate, no translation and no
temperature fallback. Keep empty outputs and repetitions. Require
one output per input. Use the [corrected number check](mac-full.md#scoring)
for all systems. Evaluate names and doses separately, check negated
phrases and inspect added numbers and medication substitutions.

## Mexican Spanish

Each row covers 151 exchanges. Word error is a percentage. The other
columns count correct fields. Name counts compare all three models.

| Voices | Audio | Medical word error | Doses | Days | Negations | Medical names | Large-v3 names | Turbo names |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| macOS | Clear | 2.01% | 151 | 151 | 149 | 106 | 102 | 98 |
| macOS | Room | 5.86% | 150 | 151 | 129 | 72 | 66 | 58 |
| Piper | Clear | 3.97% | 150 | 133 | 141 | 102 | 104 | 92 |
| Piper | Room | 5.54% | 151 | 132 | 142 | 93 | 94 | 79 |

The medical model improved spelling over Turbo in all four conditions.
Compared with standard Large-v3, it gained four and six correct names
on macOS voices but lost two and one on Piper. On clear macOS clips,
seven previous misses became matches and three matches became misses.

- The medical model returned citalopram for escitalopram eight times
  across both sets. These include repeats of the same scripts. The
  exact-name check tracks 46 names and can miss other substitutions.
- On macOS room 078 it wrote "19.080 miligramos" for 80 mg and lost
  lisinopril. On room 000 it wrote "Dos centímetros" for "No sentí
  mareos". Standard Large-v3 made both errors. With Piper, the medical
  model recovered both phrases but wrote "14 vidas" for "14 días" on 000.
- On clear Piper 067 it wrote "80 mil gramos" for 80 mg. No transcript
  received a spelling or dose correction.

## English stress test

Each row covers 153 exchanges. Word error is a percentage. The other
columns count correct fields. Name counts compare all three models.

| Voices | Audio | Medical word error | Doses | Days | Negations | Medical names | Large-v3 names | Turbo names |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| macOS | Clear | 0.52% | 153 | 153 | 153 | 132 | 132 | 107 |
| macOS | Room | 1.91% | 153 | 153 | 153 | 111 | 112 | 80 |
| Piper | Clear | 0.89% | 152 | 153 | 153 | 122 | 121 | 88 |
| Piper | Room | 1.45% | 152 | 153 | 153 | 108 | 104 | 67 |

On macOS clear speech, four spelling gains and four losses canceled
out against standard Large-v3. On Piper clear 044 and room 053, both
models wrote 15 mg instead of 50 mg. On room 113 both inserted "20"
before "notes".

## Short answers and silence

Each cell counts matches out of ten using the [reply rule](answers.py).
The last column checks only for an invented yes or no. Each language
has four distinct isolated macOS replies across ten positions.

| Voices | Language | Isolated no | No after question | Yes after question | No answer on silent controls |
| --- | --- | ---: | ---: | ---: | ---: |
| macOS | Spanish | 10 | 10 | 10 | 10 |
| Piper | Spanish | 2 | 2 | 4 | 10 |
| macOS | English | 10 | 10 | 10 | 10 |
| Piper | English | 8 | 9 | 9 | 10 |

On ten minutes of isolated silence and noise per language, the medical
model added 20 Spanish words and 30 English words. The limit is five.
Both sets use the same non-speech files.

## Decision

Keep Turbo as the baseline. The medical model missed every medication
spelling threshold and still changed doses and negations. The Spanish
gain over standard Large-v3 depended on the voices. The comparison
cannot separate fine-tuning effects from quantization and conversion.

All 1,456 outputs were present on MacBookPro18,3 running macOS 26.7.3.
The two sets repeat scripts, including the disputed synthetic examples.
These results do not establish human intelligibility, real-room accuracy
or Windows performance.
