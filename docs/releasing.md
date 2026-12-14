# Preparing a GameRoute release

## Review before distribution

The current builds are unsigned. The owner still needs to choose the project license and review dependency notices and distribution terms for each platform. The packaging script collects available notices from local Cargo and npm packages and the Rust installation. Review these files and any bundled runtime or loader separately. Set the repository variable `DEB_MAINTAINER` to a real maintainer name and contact address before distribution. Local test packages use the reserved address `release@example.invalid` when the variable is unset.

1. Update the version in both Cargo manifests, Tauri config, npm manifest and lockfiles, then refresh the release notes, README, changelog and benchmark report. Run `python scripts/package.py version` with Python 3.11 or later. The command checks the application versions and both Cargo locks. A tag must match exactly, for example `v0.5.0`.
2. Run the checks in [CONTRIBUTING.md](../CONTRIBUTING.md) and the separate [native ICMP check](cli.md#cli-build-and-tests) on machines that permit it. Repeat the [benchmark](benchmarks.md) and record the host and raw data. Refresh the images with `node scripts/capture.mjs --gif` from the desktop directory after building the preview and installing Chromium. GIF generation requires FFmpeg.
3. Use **Actions → GameRoute release → Run workflow** on the intended branch for a dry run. Download the combined GameRoute-downloads artifact. Manual runs build and test both platforms without creating a release.
4. Test on clean machines. Run each installer, launch the desktop app, compare simulated paths, stop a test and reopen it in History. Try an invalid hostname. Run a permitted local ICMP test, then check that uninstalling the package leaves your test data intact. Repeat with the portable downloads.
5. When ready, push a matching version tag to the GitHub repository. The release workflow builds the tagged source, validates the packages and attaches the files to a **draft**. Only the draft job has write permission. Review the final assets, notes, signing status, normal CI checks and license before manually publishing. No social posts are sent.

The automated Windows smoke test uses a disposable runner. It installs silently, checks program files and the Start menu shortcut, runs the CLI demo and uninstalls while verifying that an unrelated file survives. The Linux job validates the menu entry, extracts the Debian package, compares both executables and runs its CLI demo. These checks leave the native desktop interaction tests for manual review.

## Build locally

Use the [desktop prerequisites](development.md) and a stable Rust toolchain with rust-docs. Run these commands at the repository root on each native platform.

```sh
cargo build --locked --release -p gameroute
npm ci --prefix desktop
npm --prefix desktop run build
cargo build --locked --release --manifest-path desktop/src-tauri/Cargo.toml
```

**Windows x64** — Install NSIS 3. Set `MAKENSIS` to the path of makensis.exe if it is outside PATH. Run `python scripts/package.py windows` to create the per-user installer and portable ZIP. The default native toolchain is MSVC. GNU cross-builds require the matching WebView2 loader in the desktop output directory.

**Linux x64** — Install dpkg and desktop-file-utils. Run `python3 scripts/package.py linux` to create the amd64 Debian package and portable tarball. The desktop requires a graphical session and shared libraries. Build on the oldest supported target and check the dynamic dependencies before claiming compatibility with another distribution.

**Source and preview** — Build the standalone preview and prepare the source and launch archives.

```sh
npm --prefix desktop run build:preview
python3 scripts/package.py source
```

The packaging commands write to `release/`. Use `--cli-dir`, `--desktop-dir` and `--target` for alternate build locations and Cargo targets. The optional variables `NOTICE_MINGW`, `NOTICE_GCC` and `NOTICE_MUSL` point to local license files for cross-builds. When all seven downloads are together, run the following on Linux.

```sh
python3 scripts/package.py checksums
cd release
sha256sum --check SHA256SUMS.txt
```

Regenerate checksums after signing or changing any file. A checksum detects changed bytes. It cannot authenticate the publisher on its own.
