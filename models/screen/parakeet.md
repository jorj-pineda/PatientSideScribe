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

## Repeat the decode

Use Python 3.12 with `sherpa-onnx==2.0.4`, `numpy==2.5.5` and
`soundfile==0.14.0`. Extract the verified archive. Save this snippet as
`decode.py` outside the repository. Run
`python decode.py MODEL_DIRECTORY OUTPUT_DIRECTORY en/*.wav` on synthetic
clips. Use a separate empty output directory for each language and set.
The short reply outputs work with [answers.py](answers.py).

```python
from pathlib import Path
import sys

import sherpa_onnx
import soundfile

model, output, *clips = map(Path, sys.argv[1:])
output.mkdir(parents=True, exist_ok=True)
recognizer = sherpa_onnx.OfflineRecognizer.from_transducer(
    encoder=str(model / "encoder.int8.onnx"),
    decoder=str(model / "decoder.int8.onnx"),
    joiner=str(model / "joiner.int8.onnx"),
    tokens=str(model / "tokens.txt"),
    model_type="nemo_transducer",
    num_threads=4,
)
for clip in clips:
    samples, rate = soundfile.read(clip, dtype="float32")
    if rate != 16000 or samples.ndim != 1 or not len(samples):
        raise ValueError("Expected nonempty mono 16 kHz audio")
    stream = recognizer.create_stream()
    stream.accept_waveform(rate, samples)
    recognizer.decode_stream(stream)
    with (output / (clip.stem + ".txt")).open("x", encoding="utf-8") as file:
        file.write(stream.result.text)
```
