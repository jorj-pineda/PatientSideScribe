# Qwen3-ASR on synthetic visits

Compare the Apache-2.0 [0.6B](https://huggingface.co/Qwen/Qwen3-ASR-0.6B)
and [1.7B](https://huggingface.co/Qwen/Qwen3-ASR-1.7B) models with
unprompted Turbo on the [same subset](vocabulary.md). Use original
16 kHz mono recordings, 320 speech clips and 40 shared silence and noise
controls per model. Verify the source hashes. Keep empty and repetitive
outputs. Missing clips invalidate a run.

Use the following 4-bit conversions with MLX Audio 0.6.13 and MLX 0.33.0.
Run each model separately. Set the script language, temperature zero,
one clip per request and a 256-token ceiling. Report any capped outputs.
Use no hotwords, context, enhancement, translation or speech gate.

- [0.6B](https://huggingface.co/mlx-community/Qwen3-ASR-0.6B-4bit/tree/313d850181767edf09f00a9c289becca70e58cd0)
- [1.7B](https://huggingface.co/mlx-community/Qwen3-ASR-1.7B-4bit/tree/78a389c776a5483b2d0d4ea5494e11012e0d6159)

Score the [approved targets](README.md) in each language and condition.
Check other tracked medicines and changed numbers against scripts. Count
all words over quiet audio. Compare gains and losses on the same clips.
Any failed target rules out promotion. A pass would require a full screen,
timestamp checks and a separate assessment of desktop runtime support.
