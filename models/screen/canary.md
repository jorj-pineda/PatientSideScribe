# Canary-1B-v2 on synthetic visits

Compare [NVIDIA Canary-1B-v2](https://huggingface.co/nvidia/canary-1b-v2)
with unprompted Turbo on the [same clips as Qwen3-ASR](qwen.md).
Use [Mediform’s 8-bit MLX conversion](https://huggingface.co/Mediform/canary-1b-v2-mlx-q8/tree/0b6b32ee10f30c89e3ead7249bb636445e3019ee).
NVIDIA and Mediform list [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
This study uses the converted weights locally without redistributing them.

Verify the model files and audio hashes. Use all 320 unmodified speech
clips and 40 shared controls. Run greedy decoding with punctuation and
capitalization, one clip per request and a 256-token ceiling. Set both
languages to the script language. Use no vocabulary hints, enhancement
or speech gate. Keep empty and repeated outputs. Report capped clips.
Missing outputs invalidate the run.

Apply the [approved targets](README.md) separately for English and
Mexican Spanish in clear and simulated room audio. Count exact names
gained and lost, check other tracked names and inspect number errors.
A failure rules out this configuration. Passing would require a full
screen and separate timestamp and platform checks.
