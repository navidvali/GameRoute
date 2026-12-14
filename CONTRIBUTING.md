# Contributing to GameRoute

Start with a local demo. It shows two paths with similar average latency and different behavior when a reply is late or missing.

```sh
cargo run --locked -- demo --compare --window 3 --no-history
```

The [crate map and CLI tests](docs/cli.md#cli-build-and-tests) and [desktop guide](docs/development.md) explain where to make a change. For a first contribution, try a regression test for an input error or an improvement to the troubleshooting guide.

## Report an issue

Include the GameRoute version, platform, installation method, exact steps, expected result and actual result. Say whether the local demo reproduces it. If an issue only affects the desktop, include the webview version when available. Redact hostnames, addresses, personal paths and profile names. Avoid uploading a real history database.

## Send a change

1. Start a branch for one problem. Explain the user-visible change and how to reproduce the original behavior.
2. Add a test that fails before the fix. Use synthetic data or local loopback. Keep default tests independent of the internet, elevated privileges and tight timing assumptions.
3. Run the relevant checks below. Mention anything you could not run. For UI work include a screenshot with demo data in both themes.
4. Update the affected docs. Describe any SQLite migration, compatibility impact or change in how measurements are interpreted.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

For desktop changes, follow [the desktop setup](docs/development.md) first. Then run these checks from the repository root.

```sh
npm --prefix desktop run build
npm --prefix desktop test
cargo fmt --manifest-path desktop/src-tauri/Cargo.toml -- --check
cargo clippy --locked --manifest-path desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path desktop/src-tauri/Cargo.toml
```

When changing performance-sensitive code, include [comparable benchmark results](docs/benchmarks.md) for the same machine and build profile. Preserve the distinction between a timeout, a transport error and a cancelled request. Keep live tests under the user's control.

The project owner has yet to choose a project license. Please discuss terms with the owner before contributing code for public redistribution.
