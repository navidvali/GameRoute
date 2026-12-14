# GameRoute CLI and metric definitions

**Why compare P95?** In one run of the included UDP demo, both streams averaged about 25 ms. One had a spike and a missing reply. The other stayed steady.

| Local demo | Average RTT | P50 | P95 | P99 | Jitter | Loss | Score |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| A · Variable | 25.16 ms | 15.15 ms | 85.17 ms | 85.17 ms | 14.03 ms | 12.5% | 6 |
| B · Steady | 25.19 ms | 25.16 ms | 25.35 ms | 25.35 ms | 0.06 ms | 0% | 100 |

The demo introduces the delay and loss on purpose. Timings vary by machine. GameRoute measures the current network path and leaves routing settings and game traffic untouched.

## Try the CLI demo

Open a terminal in the extracted `cli` folder. SQLite is bundled.

**Windows x64 · PowerShell**

```powershell
.\gameroute.exe demo --compare --window 3
.\gameroute.exe history
.\gameroute.exe history --run 1
```

**Linux x64**

```sh
./gameroute demo --compare --window 3
./gameroute history
./gameroute history --run 1
```

Use the run number printed by the demo if you already have history. Both streams stay on your machine. A delays reply 4 and drops reply 5. B adds a steady delay. Watch how A's rolling numbers recover by probe 8 while the full summary still includes both issues. The original `demo` command runs A alone.

## Check a connection

Replace the example addresses with your router and a remote endpoint that accepts pings, such as a published test host for your game region. Start with two destinations and leave the test running during the problem.

```powershell
.\gameroute.exe ping 192.168.1.1 1.1.1.1 -c 120 -i 500 -t 1000 -w 20
```

On Linux, use `./gameroute` in place of `.\gameroute.exe`. In this example 1.1.1.1 is just a remote comparison point. An ICMP ping to a different service cannot measure your actual game packets.

- If both destinations spike together, repeat the test on Ethernet to check whether Wi-Fi contributes.
- If only the remote measurement spikes, compare another remote endpoint. Routing, load and how the destination handles ICMP can all affect the result.
- If every probe times out, check the endpoint and deadline. Some servers filter or deprioritize ICMP.

The program resolves each hostname once, chooses its first IPv4 address and rejects duplicates. Provide hostnames or IPv4 addresses without schemes or ports. Resolution and validation happen before probing. Each destination gets an independent worker and at most one outstanding request. A long timeout delays only that destination. A probe error stops its worker and appears separately from loss. Ctrl+C stops scheduling, waits for outstanding probes and saves partial results.

## Trace one path

Run the following local check from the installed Linux CLI. On Windows use the executable in the cli folder. Replace the loopback address with one hostname or IPv4 address to measure the current route to that endpoint.

    gameroute trace 127.0.0.1

The command resolves once and prints two measurements per hop. An asterisk indicates a missing response. It stops at the destination, an explicit unreachable response or 24 hops. Ctrl+C cancels the trace. It returns 0 for a confirmed destination, 1 for an incomplete path, 2 for an operational error and 130 for cancellation. It does not read or write history.

See [Diagnostics](diagnostics.md) for platform differences and how to interpret hop RTTs.

## Commands

```text
gameroute trace <HOST>
gameroute ping <HOST>... [-c COUNT] [-i INTERVAL] [-t TIMEOUT] [-w WINDOW] [--no-history]
gameroute demo [--compare] [-w WINDOW] [--no-history]
gameroute history [--limit N | --run ID]
gameroute --db FILE <COMMAND>
```

| Option | Default | Range | Meaning |
| --- | ---: | ---: | --- |
| `-c`, `--count` | 20 | 1–100000 | Probe count per destination |
| `-i`, `--interval` | 1000 ms | 100–60000 ms | Minimum interval between starts on one worker |
| `-t`, `--timeout` | 1000 ms | 50–10000 ms | Reply deadline per ICMP request |
| `-w`, `--window` | 20 | 3–1000 | Most recent completed probes per destination |
| `-l`, `--limit` | 10 | 1–100 | Recent runs to display, including all their targets |

The live RTT column shows the current reply. The remaining metrics cover the rolling window. The summary and history use the full run. Exit codes are `0` for a successful command, `1` for all probes timing out across all targets, `2` for argument or operational errors, and `130` for an interrupted measurement.

## Read the metrics

- **RTT** measures round-trip time. Only successful replies contribute to latency statistics. Windows IP Helper reports whole milliseconds, so a very fast reply can show 0.00 ms.
- **P50, P95 and P99** use nearest rank. Sort the successful RTTs, then take the value at one-based position `ceil(p × replies / 100)`. With seven replies, P95 and P99 both equal the maximum. Use longer runs for more useful tail estimates.
- **Jitter** is the mean absolute difference between adjacent successful RTTs. A timeout breaks the pair, as does the start of the rolling window. Missing estimates display as `n/a`.
- **Loss** counts timed-out probes as a percentage of completed probes. A timeout occupies a window slot. Socket and setup errors never count as timeouts.

### Quality score

This experimental 0–100 heuristic helps compare equivalent tests. Start at 100 and subtract the following penalties, then clamp to 0–100 and round to the nearest integer.

| Input | Penalty |
| --- | --- |
| P95 | 0.5 points per millisecond above 30 ms |
| Jitter | 1.5 points per millisecond above 3 ms |
| Loss | 4 points per percentage point of loss |

Scoring needs three completed probes and one adjacent pair of replies. Three or more probes with no replies score 0. Other insufficient data displays as `n/a`. These weights are project defaults. A short run or a host that filters ICMP can produce a misleading score. Check the underlying measurements before changing your setup.

## Local history

By default both demo and ICMP sessions save to an unencrypted SQLite file. The CLI prints its path and the run ID. Demo runs are clearly labeled.

- Windows uses `%LOCALAPPDATA%\GameRoute\history.sqlite3`.
- Linux uses `$XDG_DATA_HOME/GameRoute/history.sqlite3` or `~/.local/share/GameRoute/history.sqlite3`.
- Use `--db FILE` to select another file in an existing directory. Supply the same option when reading it.
- Use `--no-history` on a measurement to skip opening or writing the database. Keep private history files out of your Git repository.

Each run records its UTC start, settings, hostnames, resolved addresses, errors, summaries and per-probe observations. Elapsed milliseconds refer to completion time from the common start. Raw RTTs use integer nanoseconds and a timeout is stored as SQL NULL. All destinations commit together at the end, including a normal Ctrl+C stop. A forced process kill can discard the unsaved run. History is kept until you remove it. GameRoute sends no telemetry.

## CLI build and tests

Use stable Rust and a native C compiler and linker for your platform. The C compiler builds bundled SQLite. A separate SQLite installation is unnecessary.

```sh
cargo run --locked -- demo --compare --window 3 --no-history
cargo build --release --locked
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

The executable appears under `target/release/`. Tests cover percentile calculations, window boundaries, concurrent workers, cancellation, loss, local UDP, SQL transactions, history across processes and CLI validation. Run the additional native ICMP test on a host that permits ping.

```sh
cargo test --locked -p gameroute --test cli trace_loopback -- --ignored
cargo test --locked -p gameroute --test cli native_loopback -- --ignored
```

GitHub Actions includes this native check on Windows and Linux. Linux ICMP datagram sockets depend on the local ping group range and container policy. If ping sockets are unavailable, the UDP demo and default tests still work.

| Workspace crate | Responsibility |
| --- | --- |
| `crates/core` | Windows IP Helper, Linux ping sockets, concurrent scheduling, cancellation, statistics and scoring |
| `crates/storage` | Versioned SQLite schema, transactional writes, session summaries and raw observations |
| `crates/cli` | Argument parsing, terminal display and integration tests |
| `desktop/src-tauri` | Native session control, live updates and historical queries |
| `desktop/src` | React interface, charts, settings and profiles |
