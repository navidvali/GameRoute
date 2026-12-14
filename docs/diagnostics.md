# Investigating a lag spike

Open **Diagnostics** beside the spike count on a finished test or a saved session. Select a server to inspect its path, spike events and earlier measurements. The browser preview opens with a fully simulated example. No public hosts are contacted by the demo.

![Eight simulated hops, including a silent fourth hop, and the selected server's lag events](diagnostics.png)

## Choose a game region

Put a published ping endpoint for each region of the same game in a profile. Run one test so the regions are observed under similar conditions. A router or a public DNS server can be useful in a separate diagnostic profile, but mixing either with game regions may cause the closest local device to win.

The recommendation uses the highest [quality score](cli.md#read-the-metrics) among eligible endpoints. Lower loss, P95 latency and jitter break ties in that order. An exact tie yields no recommendation. A test stopped early cannot produce a winner. At least two targets must finish all requested probes without an error, have three or more successful replies, less than 50% loss, a positive score, measured P95 and measurable jitter. Compare several sessions before changing regions. The app cannot infer locations, see server population or predict the behavior of game traffic.

## Find a spike

The latency chart marks spikes for the selected server with red circles. Red ticks at the bottom indicate timeouts. The Diagnostics list includes probe number, elapsed time, RTT and increase over baseline. It covers the full test even when the chart shows only the last minute.

For every successful probe, collect replies from the **previous 20 probes**. With at least three replies, compute their median and the median absolute deviation from that median (MAD). Flag the new RTT when its increase over the median reaches the largest of 15 ms, 40% of the median and four times MAD. Timeouts remain gaps, including during the warmup period. This heuristic flags abrupt increases. A sustained slowdown can become the new baseline. To limit chart clutter only the latest 100 visible spike markers are drawn. Reports include the full list.

## Read a route

In the native desktop app, select **Trace now** on one server. For an old session the destination is its saved IPv4 address. The trace shows the path **at the time you click**. Opening Diagnostics or a history entry does not send probes. Leave the results page or select **Stop trace** to cancel. Traces remain in the current results view and are excluded from SQLite. Export a report to keep a snapshot.

- The native tracer tries two probes per hop with a 700 ms deadline per probe, up to 24 hops. Windows uses IP Helper ICMP echo with a hop limit. Linux uses UDP to port 33434 with the socket error queue. The implementation requires no external traceroute command.
- Each row shows the fastest reply matching that hop's status. Hover or focus a row to inspect both samples. A destination reply takes precedence over an unreachable or transit reply. An explicit unreachable ends the trace.
- Each bar is the round trip from this device. Change is the difference between adjacent responding hops. A decrease is possible when routers use different return paths or response priorities. A missing reply breaks that comparison.
- If a middle hop stays silent and later hops answer, traffic continued beyond it. Compare repeated end-to-end measurements before concluding the path deteriorated. One slow hop cannot locate a fault. A different transport may take a different route from the game.

The demo always uses a simulated path with reserved example addresses. No route is inferred from UDP demo timings.

## Compare sessions

Select an earlier test in **Earlier tests**. The comparison shows this test minus the selected one for average RTT, P95, jitter and loss. For example, loss rising from 1% to 3% is a change of +2 percentage points. A dash means one of the measurements is unavailable. Prefer sessions of similar length, interval and time of day.

Only earlier saved tests in the recent history list qualify. Real tests match on resolved IPv4 address even if labels change. A hostname that resolves differently will not match. Demo tests match by label and remain separate from real tests. Interrupted baselines and failed targets are excluded.

## Save a report

Select **Text** for a readable summary or **JSON + samples** for raw observations. Reports cover every server in the run, plus the selected server's route snapshot and comparison when available. JSON observations are pairs of elapsed milliseconds and RTT milliseconds. A null RTT represents a timeout.

Names and IP addresses are omitted by default. Reports still include UTC times, timing data and route shape. Review the file before sharing. Enabling **Include names and IP addresses** adds endpoint names, resolved IPs and route responders. Native reports use new filenames in Downloads. Browser downloads follow browser settings. Exports are independent of the option to save history.
