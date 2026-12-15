<p align="center" dir="ltr"><strong>English · Full guide</strong>　<a href="README.fa.md"><kbd>　فارسی · راهنمای ساده　</kbd></a></p>

<p align="center"><img src="desktop/src-tauri/icons/icon.png" width="82" alt=""></p>

<h1 align="center">GameRoute</h1>

<p align="center"><strong>Find the spikes your average ping hides.</strong><br>
Network diagnostics for gamers on Windows and Linux.</p>

<p align="center"><a href="#try-it-in-30-seconds">Quick start</a> · <a href="docs/diagnostics.md">Diagnostics</a> · <a href="docs/cli.md">CLI reference</a> · <a href="CONTRIBUTING.md">Contribute</a></p>

Two connections can both average 25 ms. One delivers steady replies. The other stalls just as you enter a match. GameRoute shows the difference with per-probe charts, percentiles and a timeline of lag spikes.

![GameRoute comparing three simulated regions, switching charts and inspecting a route](docs/launch/demo.gif)

## Try it in 30 seconds

**Desktop** — Choose **Europe demo → Start test**, then open **Diagnostics**. The demo adds delays and missed replies on your own machine. The city names are illustrative.

**From source** — With stable Rust and a C compiler installed, run this from the project root.

```sh
cargo run --locked -- demo --compare --no-history
```

Watch stream A at probes 4 and 5. Compare its P95 and loss with steady stream B. This demo uses local UDP and saves no history.

## What can I learn?

| Question | What to try |
| --- | --- |
| Which game region should I pick? | Compare up to eight regional ping endpoints in one test. Review the recommendation alongside loss, P95 and jitter. |
| Was that spike on my Wi-Fi? | Compare your router and a remote host, then repeat over Ethernet. Simultaneous spikes are a clue worth investigating. |
| Has my connection changed? | Open an earlier test of the same IP and compare latency, jitter and loss. |
| What can I send to support? | Export a text summary or JSON samples. Names and IPs are hidden by default. |

![Diagnostics showing a simulated route with a silent fourth hop and a responding destination](docs/diagnostics.png)

A silent intermediate router can still forward traffic. GameRoute measures the current path and leaves routing unchanged. [How to interpret the measurements](docs/diagnostics.md)

## Build the desktop app

Install the [platform dependencies](docs/development.md), Rust and Node.js 22.12 or newer. From the repository root run these commands.

```sh
cd desktop
npm ci
npm run desktop
```

For the standalone simulated preview, run `npm run build:preview` in the same directory and open `preview/index.html`.

## Install a packaged build

Version 0.5.0 is an unsigned release candidate. If you have the release files, choose one package for your platform.

**Windows x64** — Run `GameRoute-0.5.0-Setup-x64.exe` for a per-user installation. Launch GameRoute from the Start menu. For portable use, extract the whole ZIP and run `GameRoute.exe`. Keep the bundled WebView2 loader beside the app when present. The desktop requires the Microsoft Edge WebView2 Runtime. The builds are unsigned. Uninstall from Windows Settings to remove installed program files while retaining local history and profiles.

**Debian or Ubuntu x64** — From the download folder run `sudo apt install ./gameroute_0.5.0_amd64.deb`. Launch GameRoute from the application menu or run `gameroute-desktop`. The CLI command is `gameroute`. To remove the package, use `sudo apt remove gameroute`. User history remains in your home directory.

**Portable Linux x64** — Extract the tarball, enter the GameRoute folder and run `./GameRoute` in a graphical session. The desktop needs GTK 3, WebKitGTK 4.1 and a compatible glibc. The separate `cli/gameroute` executable runs without a graphical session.

Compare your download's SHA-256 digest with the matching line in `SHA256SUMS.txt`. On Windows, use `Get-FileHash .\GameRoute-0.5.0-Setup-x64.exe` in PowerShell. On Linux use `sha256sum gameroute_0.5.0_amd64.deb`.

## First test

1. The monitor opens on illustrative data. Select **Start test** with **Europe demo** selected to try three simultaneous UDP streams on loopback. The city names are labels for simulated paths. No public servers are contacted in demo mode.
2. For a network test, choose **Game profiles → New profile**. Name the game or region group and enter a label and hostname or IPv4 address per server. Omit URL schemes and ports. Save the profile and select **Start test**. A single entry of `127.0.0.1` checks ICMP on the local device.
3. Select a server row to focus its metrics. Toggle the colored names to hide or show chart lines. Change the time range or switch between latency and jitter. The red ticks on the latency chart mark timeouts.
4. Select **Stop test** for a partial summary, or wait until every worker finishes. Under **History**, open a saved session to see its charts and compare its servers.
5. Use the settings icon for probe count, interval, ICMP deadline and saving preferences. Use the sun or moon icon to switch between dark and [light](docs/light.png) themes.

The browser preview is a self-contained HTML file. It simulates the demo, supports the profile editor, and keeps up to 30 runs in browser storage where available. Real ICMP requests, UDP loopback and SQLite history require the native app. No networking API is exposed to a browser or remote client.

## How to interpret the results

Live cards use the latest 20 completed probes per server. Final results and history cover the complete run. The chart plots individual RTTs or absolute changes between neighboring successful replies. A timeout breaks the jitter pair. P95 and P99 describe the slowest part of the measured latency distribution. A very short test can give the same value for both. The 0–100 quality score is an experimental comparison heuristic.

For a useful baseline, compare your router with a published test host in your game region. Some services limit ICMP replies. Measured probe loss alone cannot establish in-game packet loss. GameRoute 0.5 measures your current path. It does not reroute traffic, connect to a VPN or change system settings.

[CLI usage, calculations and score formula](docs/cli.md) · [Desktop development and tests](docs/development.md) · [Benchmarks](docs/benchmarks.md) · [Troubleshooting](docs/troubleshooting.md)

## Data and privacy

The desktop app and CLI share the same unencrypted SQLite database, including v0.2 history. The app lists the most recent 100 runs. Saved information includes target names, resolved IPv4 addresses, timestamps, settings, errors and individual RTTs or timeouts. The app saves on completion or a normal stop. Closing it mid-test can discard that session.

- Windows stores the database in `%LOCALAPPDATA%\GameRoute\history.sqlite3`.
- Linux uses `$XDG_DATA_HOME/GameRoute/history.sqlite3` or `~/.local/share/GameRoute/history.sqlite3`.

Disable **Save test history on this device** to skip saving future measurements. Profiles, display theme and settings are stored separately in the local webview. Deleting a profile leaves earlier results intact. No accounts, telemetry or relays are required.

## Project resources

[What changed](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) · [Preparing a release](docs/releasing.md) · [Watch the demo](docs/launch/demo.gif)


## Under the hood

The Rust core schedules one worker per destination. Windows uses IP Helper and Linux uses datagram sockets. The CLI and Tauri desktop share the measurement engine and SQLite history. React and TypeScript render the live charts.

[Build and test](docs/development.md) · [Benchmarks](docs/benchmarks.md) · [Changelog](CHANGELOG.md) · [Contribution guide](CONTRIBUTING.md)

## License

A project license has not yet been selected.
