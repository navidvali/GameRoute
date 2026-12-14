# Performance measurements for GameRoute 0.5.0

This benchmark measures the cost of local analysis and SQLite history. It sends no network traffic. The results say nothing about internet speed or the effect of changing routes.

| Operation | Median | P95 |
| --- | ---: | ---: |
| Recompute statistics over 20 observations | 0.270 µs | 0.388 µs |
| Summarize one 600-probe series | 11.208 µs | 13.110 µs |
| Commit eight 600-probe series, including summaries | 8.059 ms | 11.850 ms |
| List the last 10 runs with 80 target summaries | 0.188 ms | 0.255 ms |
| Read the raw observations for all eight series | 0.533 ms | 0.659 ms |

The measured machine was a shared Linux x86-64 workspace running Debian 13 with an Intel Xeon Platinum 8573C and Rust 1.100.1. The database was a temporary file on workspace storage with SQLite's default journal settings and a warm OS cache. Results vary with load, disk and filesystem. They exclude desktop rendering, DNS, networking and application startup.

## Reproduce

From the source root, run the following command on a machine with a C compiler and stable Rust.

```sh
cargo bench --locked -p gameroute-storage --bench session > my-results.csv
```

The harness uses eight synthetic traces of 600 samples each, with deterministic RTTs and a timeout every 53 probes. Each operation gets three warmup calls and 31 timed batches. The CSV lists the number of operations per batch. Timings use the average per operation in each batch and nearest-rank percentiles across batches. A write includes summary calculation and one transaction. A read fetches the eight raw traces by run ID. The harness checks round-trip fidelity before measuring and removes its own temporary database on completion.

[Raw results in microseconds](benchmarks.csv)
