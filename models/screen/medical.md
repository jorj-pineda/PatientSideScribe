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
