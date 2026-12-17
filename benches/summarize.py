#!/usr/bin/env python3
import csv
import statistics
import sys
from collections import defaultdict

values = defaultdict(list)
with open(sys.argv[1], newline="") as source:
    for row in csv.reader(source):
        implementation, operation, seconds, iterations, checksum = row
        values[implementation, operation].append((float(seconds), int(iterations), checksum))

for (implementation, operation), samples in values.items():
    checksums = {sample[2] for sample in samples}
    assert len(checksums) == 1, (implementation, operation, checksums)
    seconds = [sample[0] for sample in samples]
    iterations = samples[0][1]
    best = min(seconds) * 1e6 / iterations
    mean = statistics.mean(seconds) * 1e6 / iterations
    print(f"{implementation},{operation},best={best:.3f}us,mean={mean:.3f}us,checksum={seconds and samples[0][2]}")
