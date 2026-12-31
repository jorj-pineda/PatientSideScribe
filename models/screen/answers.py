"""Score the last word of synthetic reply controls without changing transcripts."""

import argparse
from pathlib import Path
import re
import unicodedata


def outcome(text, language):
    positive = "yes" if language == "en" else "si"
    normalized = unicodedata.normalize("NFD", text.lower())
    words = re.findall("[a-z]+", "".join(c for c in normalized if not unicodedata.combining(c)))
    answers = set(words) & {"no", positive}
    if not answers:
        return "absent"
    if len(answers) > 1 or words[-1] not in answers:
        return "ambiguous"
    return "negative" if words[-1] == "no" else "positive"


def score(directory, language):
    for group in ("isolated", "question", "positive", "silent"):
        expected = {"silent": "absent", "positive": "positive"}.get(group, "negative")
        missed = []
        for index in range(10):
            text = (directory / f"{group}{index}.txt").read_text(encoding="utf-8")
            if outcome(text, language) != expected:
                missed.append(index)
        print(f"{group}: {10 - len(missed)}/10 matched, inspect {missed}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("language", choices=("en", "es"))
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    score(args.directory, args.language)
