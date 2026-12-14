## GameRoute 0.5.0

Compare up to eight destinations, inspect latency spikes and jitter, and revisit saved sessions. Open **Diagnostics** to trace one server, review spikes, compare earlier sessions and export a report. The server recommendation ranks eligible destinations in your test. The new CLI command is gameroute trace HOST. Native traces show the current path and remain temporary. The browser demo simulates the route.

| Download | How to start |
| --- | --- |
| Windows x64 setup | Run the installer and open GameRoute from the Start menu. The WebView2 Runtime is required. |
| Debian or Ubuntu amd64 | Run `sudo apt install ./gameroute_0.5.0_amd64.deb` in the download directory. |
| Windows ZIP or Linux tarball | Extract the whole archive. Run GameRoute or open the cli folder. Linux desktop requires GTK 3 and WebKitGTK 4.1. |
| HTML preview | Open locally for a simulated demo with no live network tests. |
| Source ZIP | Includes build instructions, tests and benchmark results. |
| Launch ZIP | Includes a demo GIF, logo, social image and sample copy. |

The builds are unsigned. Compare your download with its entry in `SHA256SUMS.txt`. Existing local history is compatible. To try the app without contacting remote hosts, choose **Europe demo** and **Start test**.

GameRoute measures the current path. ICMP loss can reflect filtering. The app does not change routes or tunnel game traffic.
