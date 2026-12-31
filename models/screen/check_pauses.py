"""Audit Silero sample intervals against a synthetic visit timeline."""

import argparse
import json
from pathlib import Path


def audit(events, spans):
    if not events:
        raise ValueError("Expected a nonempty timeline")
    length = events[-1][3]
    previous = 0
    for start, end in spans:
        if not previous <= start < end <= length:
            raise ValueError("Expected ordered, non-overlapping intervals inside the visit")
        previous = end

    missed = []
    clipped = []
    unexpected = []
    previous = 0
    for label, kind, start, end in events:
        if start != previous or end <= start:
            raise ValueError("Expected contiguous events starting at sample zero")
        previous = end
        if kind == "pause":
            # Ignore one second at either edge to allow speech padding.
            if any(left < end - 16000 and right > start + 16000 for left, right in spans):
                unexpected.append(label)
        elif kind in ("reply", "exchange"):
            retained = sum(
                max(0, min(end, right) - max(start, left)) for left, right in spans
            )
            if not retained:
                missed.append([kind, label])
            elif retained < end - start:
                clipped.append([kind, label, end - start - retained])
        else:
            raise ValueError("Unknown event type")

    return {
        "missed": missed,
        "partial_samples_removed": clipped,
        "pause_interiors_kept": unexpected,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("events", type=Path)
    parser.add_argument("spans", type=Path)
    args = parser.parse_args()
    timeline = json.loads(args.events.read_text())
    [intervals] = json.loads(args.spans.read_text())
    print(json.dumps(audit(timeline, intervals)))
