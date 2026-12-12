#!/usr/bin/env python3
"""usage: seeds.py REFERENCE_DIR FRACTION RUNTIME_DIR RUNTIME_DIR RUNTIME_DIR... [--names]

Where a layout is random, as a particle system Unity seeds anew each play draws it, the reference is one layout of many:
for runtimes replayed under different seeds (`replay/render.sh RECORDING OUT SEED`), prints each one's rest overlap
with the reference within and above the frame's bottom FRACTION of rows, and the rest overlap within it between each
pair of runtimes. `reference_reads_as_a_seed` is whether the mean overlap within against the reference lies within the
range of the pairs'."""
import itertools
import json
import statistics
import sys
from pathlib import Path

sys.dont_write_bytecode = True
from names import names
from compare import background, image, settle_render, split_overlap


def main(reference, fraction, runtimes):
    reference = Path(reference)
    bg = background(reference)
    name = settle_render(reference)
    ref = image(reference / name)
    runs = {r: image(Path(r) / name) for r in runtimes}
    if any(run is None or run.shape != ref.shape for run in runs.values()):
        sys.exit("a runtime lacks the reference's rest render at its size")
    against = {r: split_overlap(bg, ref, run, fraction) for r, run in runs.items()}
    pairs = [split_overlap(bg, runs[a], runs[b], fraction)["within"] for a, b in itertools.combinations(runs, 2)]
    if None in pairs or any(a["within"] is None for a in against.values()):
        sys.exit("a render covers nothing within the bottom rows")
    mean = statistics.fmean(a["within"] for a in against.values())
    result = {
        "row": next(iter(against.values()))["row"],
        "reference": against,
        "reference_within_mean": mean,
        "pairs_within": pairs,
        "pairs_within_range": [min(pairs), max(pairs)],
        "reference_reads_as_a_seed": min(pairs) <= mean <= max(pairs),
    }
    print(json.dumps(result, indent=1, sort_keys=True))


if __name__ == "__main__":
    names()
    if len(sys.argv) < 6:
        sys.exit("seeds.py takes at least three runtimes, so their pairs give a range\n" + __doc__)
    fraction = float(sys.argv[2])
    if not 0 < fraction < 1:
        sys.exit("FRACTION is a fraction of the frame's rows between 0 and 1")
    main(sys.argv[1], fraction, sys.argv[3:])
