# Troubleshooting GameRoute

| What happened | What to try |
| --- | --- |
| Windows cannot find the loader | Keep the entire portable folder together. For the GNU build, keep WebView2Loader.dll beside GameRoute.exe. Install the Microsoft Edge WebView2 Runtime if it is missing. |
| Linux cannot load WebKitGTK or GTK | Use the Debian package on a compatible system to resolve dependencies. Use the CLI if the machine has no graphical session. |
| The monitor has a demo badge | Select Game profiles, create a profile and add a real ping endpoint. A browser preview can simulate the demo only. |
| A server fails validation | Enter a plain ASCII hostname or four decimal IPv4 octets. Remove schemes, paths, ports and leading zeroes. Two different names can resolve to the same address. |
| Linux denies access to ping sockets | Use the local UDP demo to check the app. Ask the system administrator whether ICMP datagram sockets are allowed for your group or container. |
| Every request times out | Try your router or a known ping endpoint. Increase the deadline if appropriate. ICMP filtering can look like loss. |
| No score appears | Wait for three completed probes and two neighboring successful replies. Three or more timeouts with no replies score zero. |
| History is busy or unreadable | Close other writers and retry. Preserve the original file and any SQLite journal files before attempting recovery. To continue in the CLI choose a new database with `--db` or skip saving with `--no-history`. |
| Browser preview cannot save tests | Use a browser that allows local storage or use the desktop app. Existing browser history and desktop history are separate. |

If the problem persists, include your OS, app version, what you tried and the exact error. Redact private addresses, hostnames, local paths and any screenshots that reveal them.

## Diagnostics

- **No clear pick** — Use comparable regional test hosts and let the full test finish. A tie, errors or insufficient replies can leave too few eligible servers.
- **No earlier match** — Save two completed sessions of the same server. Check whether its resolved IP address changed. A stopped prior test is excluded.
- **Trace fails or times out** — Run the local CLI trace first. A network or OS may restrict the transport. Windows uses ICMP and Linux uses UDP. A trace timeout by itself cannot establish a connection problem.
- **No report appears** — Native builds save in Downloads. Check the reported path, folder permissions and free space. In the browser, check the download list. Text reports are smaller than JSON for large CLI sessions.
