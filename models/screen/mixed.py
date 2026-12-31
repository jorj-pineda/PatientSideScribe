"""Run the matched speech screen on the synthetic pronunciation set."""
import argparse
import array
import hashlib
import json
from pathlib import Path
import random
import subprocess
import wave

RATE = 16000
VOICES = ("Eddy", "Flo", "Reed")


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def cases():
    for order in ("en-es", "es-en", "en-en", "es-es"):
        first, second = order.split("-")
        for i in range(12):
            # Each name appears once in each frame and position per order.
            j = (1 - i // 6) * 6 + (i + 3) % 6
            speed = 180 if i % 2 else 135
            a = f"{first}-{VOICES[i % 3]}-{speed}-{i:02}"
            b = f"{second}-{VOICES[(i + 1) % 3]}-{315 - speed}-{j:02}"
            yield order, a, b


def samples(folder, row):
    path = folder / (row["key"] + ".wav")
    if sha(path) != row["sha"]:
        raise ValueError(f"Changed input {row['key']}")
    with wave.open(str(path)) as wav:
        if wav.getparams()[:3] != (1, 2, RATE):
            raise ValueError("Expected mono 16-bit PCM at 16 kHz")
        return array.array("h", wav.readframes(wav.getnframes()))


def prepare(folder, out):
    rows = {r["key"]: r for lang in ("en", "es")
            for r in json.loads((folder / f"{lang}.json").read_text())}
    manifest = []
    for order, a, b in cases():
        x, y = samples(folder, rows[a]), samples(folder, rows[b])
        for condition, offset in (("turns", len(x) + RATE // 4), ("overlap", len(x) // 2)):
            mix = array.array("h", [0]) * max(len(x), offset + len(y))
            for start, signal in ((0, x), (offset, y)):
                for i, value in enumerate(signal, start):
                    mix[i] += value // 2
            path = out / f"{len(manifest):03}.wav"
            with wave.open(str(path), "wb") as wav:
                wav.setparams((1, 2, RATE, 0, "NONE", "none"))
                wav.writeframes(mix.tobytes())
            manifest.append(dict(file=path.name, order=order, condition=condition,
                                 offset=offset, sha=sha(path), speakers=[rows[a], rows[b]]))
    return manifest


def run(args):
    catalog = json.loads(Path(__file__).resolve().parents[1].joinpath("whisper.json").read_text())
    pin = next(m for m in catalog["candidates"] if m["id"] == "large-v3-turbo")
    if sha(args.model) != pin["sha256"]:
        raise ValueError("Wrong Turbo weights")
    args.output.mkdir()
    rows = prepare(args.voices, args.output)
    if args.pilot:
        rows = rows[:2]
    (args.output / "pairs.json").write_text(json.dumps(rows, ensure_ascii=False, indent=2))
    for trial in range(2):
        batch = rows.copy()
        random.Random(62 + trial).shuffle(batch)
        prefix = args.output / f"pass{trial}"
        prefix.mkdir()
        cmd = [args.cli, "-m", args.model, "-l", "auto", "-bs", "1", "-bo", "1",
               "-nf", "-otxt", "-t", "4"]
        for row in batch:
            cmd += ["-f", args.output / row["file"], "-of", prefix / row["file"]]
        with (prefix / "run.log").open("w") as log:
            subprocess.run(cmd, stdout=log, stderr=log, check=True)
        for row in batch:
            (prefix / (row["file"] + ".txt")).read_text()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("cli", "model", "voices", "output"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--pilot", action="store_true")
    run(parser.parse_args())
