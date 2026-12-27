# Parakeet on the Turbo clips

Check whether [NVIDIA Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3)
meets the [approved targets](README.md) in both languages. NVIDIA lists
CC BY 4.0 for the model. This study distributes no weights.

Use the [sherpa-onnx int8 conversion](https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2).
Verify the 488140948-byte archive against SHA-256
`45894326b0394a80b928be7f80dad937e94275acd0ebbd8de356c95f4d539f9d`.

Run one greedy pass with sherpa-onnx 2.0.4 on four CPU threads.
Give each new stream only the 16 kHz mono samples. Use no prompt or
speech filter. Parakeet infers the language. The saved [greedy Turbo
baseline](results.md) used the script language.

Verify all 648 audio hashes. Keep every output, including empty replies.
A missing result invalidates the run. Score both sets with the same
rules. Repeat the [short reply checks](context.md) separately on all
80 clips. Keep the current baseline if any target fails.
