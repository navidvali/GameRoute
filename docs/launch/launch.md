# Introducing GameRoute

## GitHub description

Compare ping spikes, jitter and ICMP loss across up to eight servers. Review local history in a Windows or Linux desktop app or use the Rust CLI.

**Suggested topics** — rust, tauri, react, gaming, network-monitoring, ping, latency, jitter, packet-loss, sqlite, traceroute

## Short post

Two routes can average 25 ms and feel completely different. I built GameRoute to show the spikes that get lost in that average.

Pick your router and a regional ping endpoint, run a test, then compare the traces side by side. See individual spikes, compare with a previous session and export a report with names and IPs hidden by default. There's also a demo you can try without contacting a public server.

I'd love feedback from Windows and Linux players. Which part of the graph helped you understand a lag spike?

## Show HN title

Show HN: GameRoute – compare ping spikes and jitter across eight destinations

## A 30-second demo

1. Open the desktop demo and start a test. Explain that the three labeled paths run on loopback with artificial delays.
2. Toggle a server off and switch from latency to jitter. Point out how successive replies vary.
3. Open Diagnostics. Point out the silent fourth hop in the simulated route and the responses beyond it. Compare with a saved demo and export a text report.
4. Show where to enter a router and a regional ping endpoint. Explain that an ICMP timeout can reflect filtering. GameRoute leaves traffic and routing settings alone.

## Assets and launch checklist

- Use `social-preview.png` for the repository preview. Alt text — GameRoute's dark monitor compares three simulated paths with a latency chart and per-server statistics.
- Attach `demo.gif` to show the UI. Label its data as illustrative. Use `mark.svg` for scalable artwork and `icon.png` for a square icon.
- Before posting, choose a license, review the release notes, test the downloads on both platforms and add the actual public repository and release links. Request feedback on one specific use case. Avoid promises of lower ping or faster routing.
