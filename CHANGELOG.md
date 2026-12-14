# GameRoute changelog

## 0.5.0 · Release candidate

- Trace an individual server from the desktop app or CLI. Inspect both RTTs at each hop, silent routers, destination status and changes between adjacent responding hops.
- Detect spikes against a rolling median and highlight the selected server's events on the latency chart.
- Recommend a server from a completed multi-region test. Exclude failed or insufficient measurements and withhold a recommendation on exact ties.
- Compare a server with an earlier matching session, including changes in P95 and loss.
- Export local text summaries and JSON observations with names and addresses omitted by default.
- Try the simulated route, compare saved demo sessions and download reports in the browser preview.

Existing SQLite history remains compatible. Route snapshots are temporary and the app leaves traffic routing unchanged.

## 0.4.0 · Release candidate

- Install the Windows desktop and CLI per user, with a Start menu shortcut and an uninstaller. Debian and Ubuntu users can install an amd64 package. Portable downloads remain available.
- Identify a malformed destination before starting a test. A failed lookup names the affected target. Recover from a failed start, retry history loading and fall back to defaults for invalid saved preferences.
- Report a missing custom history database without creating an empty file. Detect inconsistent stored counts before calculating results.
- Measure report generation and SQLite reads and writes with a repeatable offline benchmark.
- Build a draft GitHub release with SHA-256 checksums. Include a standalone browser demo, screenshots, launch graphics, troubleshooting and contribution guides.

Existing SQLite history is compatible. This release measures latency, jitter and probe loss. It makes no routing changes.

## 0.3.0

- Added a Windows and Linux desktop monitor, game profiles, live charts, themes, history playback and a standalone browser demo.

## 0.2.0

- Added concurrent target comparisons, rolling metrics and local SQLite history.

## 0.1.0

- Introduced CLI latency tests, per-run statistics and a local demo.
