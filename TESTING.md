# Local verification

The Linux x86_64 musl release build ran under Ubuntu in WSL2, kernel
6.18.58.1, with nftables 1.1.6. Tests ran inside disposable network namespaces.

| Check | Observation |
| --- | --- |
| TCP | Two connections exchanged data. The third timed out under enforcement. |
| UDP | Four of eight packets passed. Two exceeded per-address limits and two exceeded the aggregate limit. |
| Adaptive | A fresh source received two packets of burst capacity instead of four after pressure activated. |
| XDP | A veth link delivered two of four local UDP packets. The map recorded two excess packets. |
| HTTPS | Login returned 200 then 429. A separate API request still returned 200. |
| Panel | Status reported 11 matches and 5 drops. Prometheus recorded 4 UDP drops. |
| Cleanup | The unrelated table survived removal. |

## Policy update time

Reproduce with `sudo unshare -n python3 tests/bench.py` after building in release mode.
The test uses the combined observe profile, discards one warmup, and measures 30
separate process invocations, including startup. The workspace was on a mounted
Windows volume. The apply operation includes a separate nftables check.

| Operation | Median | p95 |
| --- | ---: | ---: |
| Render | 9.74 ms | 10.59 ms |
| Check | 72.31 ms | 83.24 ms |
| Apply | 132.33 ms | 152.80 ms |

These figures do not establish a packets-per-second or bandwidth rating.
The tests did not involve an external target, physical NIC, production game
server, upstream filtering provider or live Discord webhook.
