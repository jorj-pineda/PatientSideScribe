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

## Results on December 27, 2026

**Keep Turbo as the baseline. Neither configuration qualifies.** Parakeet
missed the medication target in every condition. Its word error rate in
simulated room noise reached 47.3% in Mexican Spanish, against a 15% limit.

All 648 input hashes matched on MacBookPro18,3 running macOS 26.7.3.
Both sets had every expected output. Rescoring Turbo reproduced the
[published results](results.md). The table gives Parakeet counts.
Pairs combine doses and intervals. Negation uses the same phrase and
negative word checks as Turbo.

| Input | Word errors | Correct pairs | Doses | Days | Negations | Names | Turbo names |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| English clear | 153/4614 | 305/306 | 152/153 | 153/153 | 152/153 | 36/153 | 88/153 |
| English room | 172/4614 | 305/306 | 152/153 | 153/153 | 151/153 | 27/153 | 67/153 |
| Spanish clear | 248/4078 | 295/302 | 150/151 | 145/151 | 132/151 | 62/151 | 92/151 |
| Spanish room | 1930/4078 | 151/302 | 91/151 | 60/151 | 86/151 | 45/151 | 79/151 |

- Parakeet returned empty text on all 40 silence and noise controls.
  Ungated Turbo produced 40 English and 20 Spanish words in ten minutes
  per language. The earlier speech filter removed all of them.
- English clear 044 matched the scripted 50 mg with Parakeet. Turbo wrote
  15 mg. On clear 031 Parakeet wrote "pretty milligrams" for 30 mg.
- Eight clear Spanish clips changed "No tengo dudas" to "Los tengo dudas".
  Both models returned citalopram for scripted escitalopram on Spanish
  clear 115 and room 148. The name check tracks 46 exact names per language.
  It cannot rule out other substitutions or invented instructions.
- Spanish room 030 began "Another 10 milligrams de prednisona" for
  "Anoté cien miligramos de prednisona". Room 044, 077 and 111 returned
  empty text. A fresh process reproduced all four results and room 148
  byte for byte. The scorer counts missing words and language changes as
  errors. A failed unit match can reflect a language change alone.

## Short replies

Each cell counts exact matches out of ten. The silent check only detects
yes or no after a question. Spanish isolated replies included "North".

| Reply | English Turbo | English Parakeet | Spanish Turbo | Spanish Parakeet |
| --- | ---: | ---: | ---: | ---: |
| Isolated no | 6 | 7 | 0 | 0 |
| No after a question | 8 | 9 | 2 | 1 |
| Yes after a question | 9 | 7 | 5 | 4 |
| No answer word on silent controls | 10 | 10 | 10 | 10 |

These results cover one int8 conversion with automatic language detection.
They cannot isolate the effects of quantization, language selection or
synthetic pronunciation. The repeated scripts do not measure real visits.
Get independent readings of disputed clips before attributing mismatches
to a model. Keep the original references for paired comparisons.
