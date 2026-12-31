"""Print paired counts and write a per-file audit table to stdout."""
from collections import Counter
import csv
import json
from pathlib import Path
import re
import sys
import unicodedata

from mixed import cases, sha


def words(text):
    plain = "".join(c for c in unicodedata.normalize("NFD", text.lower())
                    if not unicodedata.combining(c))
    plain = plain.replace("didn't", "did not").replace("didn’t", "did not")
    tokens = re.findall(r"[a-z]+|[0-9]+(?:[.,][0-9]+)?", plain)
    aliases = {"fifteen": "15", "quince": "15", "milligrams": "mg", "miligramos": "mg"}
    return [aliases.get(t, t) for t in tokens]


def edits(ref, heard):
    previous = list(range(len(heard) + 1))
    for i, token in enumerate(ref, 1):
        row = [i]
        for j, other in enumerate(heard, 1):
            row.append(min(previous[j] + 1, row[-1] + 1, previous[j-1] + (token != other)))
        previous = row
    return previous[-1]


def measure(speakers, text):
    a, b = [words(s["text"]) for s in speakers]
    heard = words(text)
    names = sum(s["name"] in heard for s in speakers)
    doses = sum(x == "15" and y == "mg" for x, y in zip(heard, heard[1:]))
    negative, = [s for s in speakers if s["frame"] == 1]
    phrase = "i did not write" if negative["lang"] == "en" else "no escribi"
    kept = f" {phrase} " in f" {' '.join(heard)} "
    errors = edits(a + b, heard)
    return dict(words=len(a+b), errors=errors, best=min(errors, edits(b+a, heard)),
                names=names, both=int(names == 2), doses=min(2, doses), negative=int(kept))


def read(folder):
    rows = json.loads((folder / "pairs.json").read_text())
    expected = [(order, a, b, condition) for order, a, b in cases()
                for condition in ("turns", "overlap")]
    for i, (row, case) in enumerate(zip(rows, expected, strict=True)):
        filename = row["file"]
        speakers = row["speakers"]
        keys = [s["key"] for s in speakers]
        if (row["order"], *keys, row["condition"]) != case or filename != f"{i:03}.wav":
            raise ValueError(f"Unexpected pair at {i}")
        if sha(folder / filename) != row["sha"]:
            raise ValueError(f"Changed mix {i}")
        for trial in range(2):
            path = folder / f"pass{trial}" / (filename + ".txt")
            text = " ".join(path.read_text().split())
            yield dict(trial=trial, file=filename, order=row["order"], condition=row["condition"],
                       first=keys[0], second=keys[1], **measure(speakers, text), text=text)


def main(folder):
    results = list(read(folder))
    writer = csv.DictWriter(sys.stdout, fieldnames=list(results[0]))
    writer.writeheader()
    writer.writerows(results)
    groups = {"mixed": ("en-es", "es-en"), "same": ("en-en", "es-es")}
    for trial in range(2):
        for label in [*groups, "en-es", "es-en", "en-en", "es-es"]:
            for condition in ("turns", "overlap"):
                total = Counter()
                for r in results:
                    if (r["trial"] == trial and r["order"] in groups.get(label, (label,))
                            and r["condition"] == condition):
                        total.update({k: r[k] for k in ("words", "errors", "best", "names",
                                                       "both", "doses", "negative")})
                print(trial, label, condition, dict(total), file=sys.stderr)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
