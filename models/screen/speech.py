"""Print whether each synthetic WAV contains speech. Never trim the audio."""

import argparse
import hashlib
import json
from pathlib import Path

import numpy as np
import onnxruntime as ort
import soundfile as sf

SILERO_SHA256 = "1a153a22f4509e292a94e67d6f9b85e8deb25b4988682b7e174c65279d8788e3"


def speech_frames(session, path, threshold=0.5):
    audio, rate = sf.read(path, dtype="float32")
    if rate != 16000 or audio.ndim != 1 or not len(audio):
        raise ValueError("Expected nonempty mono 16 kHz audio")

    state = np.zeros((2, 1, 128), dtype=np.float32)
    padded = np.pad(audio, (64, -len(audio) % 512))
    for start in range(0, len(audio), 512):
        frame = padded[None, start : start + 64 + 512]
        probability, state = session.run(
            None, {"input": frame, "state": state, "sr": np.array(rate, dtype=np.int64)}
        )
        if probability.item() >= threshold:
            yield start, min(start + 512, len(audio))


def has_speech(session, path, threshold=0.5):
    return next(speech_frames(session, path, threshold), None) is not None


def intervals(frames, length):
    """Return half-open sample ranges in the original 16 kHz recording."""
    ranges = []
    padding = 5120  # 320 ms
    for start, end in frames:
        left = max(0, start - padding)
        right = min(length, end + padding)
        if ranges and left - ranges[-1][1] <= 16000:
            ranges[-1] = (ranges[-1][0], right)
        else:
            ranges.append((left, right))
    return ranges


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--intervals", action="store_true", help="return sample ranges per clip")
    parser.add_argument(
        "--threshold", type=float, choices=(0.1, 0.25, 0.5), default=0.5,
        help="minimum speech probability for a frame",
    )
    parser.add_argument("model", type=Path)
    parser.add_argument("clips", nargs="+", type=Path)
    args = parser.parse_args()
    weights = args.model.read_bytes()
    if hashlib.sha256(weights).hexdigest() != SILERO_SHA256:
        parser.error("Expected the pinned Silero v6.2 ONNX model")

    options = ort.SessionOptions()
    options.intra_op_num_threads = 1
    session = ort.InferenceSession(weights, options, providers=["CPUExecutionProvider"])
    if args.intervals:
        results = [
            intervals(speech_frames(session, path, args.threshold), sf.info(path).frames)
            for path in args.clips
        ]
    else:
        results = [has_speech(session, path, args.threshold) for path in args.clips]
    print(json.dumps(results))


if __name__ == "__main__":
    main()
