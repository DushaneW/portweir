"""Time local policy operations in a disposable Linux network namespace."""

import os
import statistics
import subprocess
import time

binary = os.environ.get("PORTWEIR_BIN", "target/release/portweir")
if os.readlink("/proc/self/ns/net") == os.readlink("/proc/1/ns/net"):
    raise SystemExit("Run under unshare --net")
for operation in ("render", "check", "apply"):
    timings = []
    for _ in range(31):
        start = time.perf_counter_ns()
        subprocess.run(
            [binary, operation, "examples/all.toml"],
            stdout=subprocess.DEVNULL,
            check=True,
        )
        timings.append((time.perf_counter_ns() - start) / 1e6)
    values = sorted(timings[1:])
    print(
        f"{operation}: median {statistics.median(values):.2f} ms, p95 {values[28]:.2f} ms"
    )
