# Building GameRoute

The core, storage and CLI crates share the root Cargo workspace. The Tauri desktop package has its own lockfile and depends on the core and storage crates by path. CLI-only builds do not need a webview.

## Desktop prerequisites

Use stable Rust with a native compiler and linker, Node.js 22.12 or newer and npm. For Windows use the MSVC Rust toolchain, Visual Studio C++ build tools and the WebView2 Runtime. For a Debian or Ubuntu desktop, install the native build dependencies.

```sh
sudo apt-get install build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev
```

From the repository root, build the client and run the native app.

```sh
cd desktop
npm ci
npm run desktop
```

For a release executable, use `npm run release`. The output is in `src-tauri/target/release/`. The npm scripts bundle the React client before running Cargo. On GNU Windows builds, distribute the generated WebView2 loader alongside the executable.

## Test the interface

Run these commands inside `desktop`.

```sh
npm run build
npx playwright install chromium
npm test
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

The browser tests exercise a standalone preview in Chromium. Use `npm run build:preview` to create `preview/index.html` or `npm run dev` for local frontend development. Browser mode never initiates ICMP probes. The Rust desktop tests separately exercise request validation, streamed UDP loopback, interrupted runs and SQLite history. See [CLI tests](cli.md#cli-build-and-tests) for the native ICMP test and workspace commands.

## Implementation

- Tauri commands start and cancel tests and fetch session summaries or individual traces. Native probes run outside the UI thread. Each target has one worker and at most one outstanding request.
- Progress flows through a Tauri channel. Every probe carries an elapsed timestamp and an optional RTT. A missing RTT is a timeout. Setup and socket failures have their own error field.
- Live statistics in the frontend use a 20-probe window. Rust computes the final per-target reports and writes the session as a single SQLite transaction.
- The graph preserves local extrema when reducing long series for display. Raw observations in SQLite are unchanged.
- The default example is illustrative. The desktop demo adds delays and occasional dropped replies to loopback traffic. User-defined profiles always use the native IPv4 engine.

## Diagnostics development

The route walker in the core crate schedules two measurements at each hop. Platform modules provide individual replies. Run the separate local trace integration test with `cargo test --locked -p gameroute --test cli trace_loopback -- --ignored`. The CLI and Tauri use the same walker. The Tauri channel streams progress, and the command also returns the final snapshot. Native report saving accepts a text or JSON format and uses exclusive creation inside Downloads.

The frontend computes spikes, ranking, matching and exports in the analysis module. Browser tests cover the simulated path, redacted downloads, changing baselines, threshold behavior, ties, responsive layouts and a mocked native trace with cancellation and recovery. The native window and external routes require separate checks. Compare the same endpoint from both the CLI and the app, allowing for changes in timing and path.
