"""Build GameRoute release archives from already compiled x64 binaries. Python 3.11+."""

import argparse
import html
import json
import os
import re
import shutil
import subprocess
import tarfile
import tempfile
import tomllib
import zipfile
from collections import defaultdict
from hashlib import sha256
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
APP = ROOT / "desktop"
TAURI = APP / "src-tauri"
PACK = ROOT / "packaging"
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"][
    "version"
]
PREFIX = "GameRoute-" + VERSION


def check_versions():
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", VERSION):
        raise SystemExit("Expected a three-part release version")
    versions = [
        json.loads((APP / "package.json").read_text())["version"],
        json.loads((APP / "package-lock.json").read_text())["version"],
        json.loads((APP / "package-lock.json").read_text())["packages"][""]["version"],
        json.loads((TAURI / "tauri.conf.json").read_text())["version"],
        tomllib.loads((TAURI / "Cargo.toml").read_text())["package"]["version"],
    ]
    for lock in [ROOT / "Cargo.lock", TAURI / "Cargo.lock"]:
        versions.extend(
            p["version"]
            for p in tomllib.loads(lock.read_text())["package"]
            if p["name"].startswith("gameroute")
        )
    if any(v != VERSION for v in versions):
        raise SystemExit(
            f"Package version mismatch. Expected {VERSION}, found {versions}"
        )
    if (
        os.environ.get("GITHUB_REF_TYPE") == "tag"
        and os.environ.get("GITHUB_REF_NAME") != "v" + VERSION
    ):
        raise SystemExit("Tag does not match the manifests")


def copy(src, dest):
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dest)


def zip_tree(folder, dest, name):
    with zipfile.ZipFile(dest, "w", zipfile.ZIP_DEFLATED, compresslevel=7) as z:
        for path in sorted(folder.rglob("*")):
            if path.is_file():
                z.write(path, Path(name) / path.relative_to(folder))
    with zipfile.ZipFile(dest) as z:
        if z.testzip():
            raise SystemExit(f"Archive validation failed for {dest}")


def notices(stage, target):
    deps = {}
    bodies = defaultdict(list)
    for cwd in [ROOT, TAURI]:
        output = subprocess.check_output(
            [
                "cargo",
                "metadata",
                "--locked",
                "--format-version",
                "1",
                "--filter-platform",
                target,
            ],
            cwd=cwd,
        )
        for p in json.loads(output)["packages"]:
            if p["source"]:
                deps[p["name"] + " " + p["version"]] = p
    lines = [
        f"GameRoute {VERSION} · third-party notices",
        "Cargo dependencies and build tools",
    ]
    for name, p in sorted(deps.items()):
        lines.append(f"{name}  |  {p['license'] or ''}  |  {p['repository'] or ''}")
        for file in sorted(Path(p["manifest_path"]).parent.iterdir()):
            if file.is_file() and file.name.lower().startswith(
                ("license", "licence", "copying", "copyright", "notice")
            ):
                bodies[
                    file.read_text(encoding="utf-8", errors="replace").strip()
                ].append(name)
    for name in [
        "react",
        "react-dom",
        "scheduler",
        "lucide-react",
        "@tauri-apps/api",
        "@fontsource-variable/inter",
    ]:
        module = APP / "node_modules" / name
        info = json.loads((module / "package.json").read_text(encoding="utf-8"))
        label = name + " " + info["version"]
        lines.append(label + "  |  " + info["license"])
        for file in sorted(module.glob("LICENSE*")):
            bodies[file.read_text(encoding="utf-8").strip()].append(label)
    for body, labels in bodies.items():
        lines.extend(["", "=" * 70, ", ".join(labels), "", body])
    dst = stage / "notices"
    dst.mkdir()
    (dst / "third-party.txt").write_text("\n".join(lines), encoding="utf-8")
    sysroot = Path(
        subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    )
    library = sysroot / "share/doc/rust/COPYRIGHT-library.html"
    if library.exists():
        body = library.read_text(encoding="utf-8").split("<body>")[-1]
        (dst / "rust-standard-library.txt").write_text(
            html.unescape(re.sub("<[^>]+>", "", body)), encoding="utf-8"
        )
    for name in ["MINGW", "GCC", "MUSL"]:
        filename = os.environ.get("NOTICE_" + name)
        if filename:
            copy(Path(filename), dst / (name.lower() + ".txt"))


def setup(stage, out):
    # Generate an explicit allowlist for uninstall. Never recurse through the install folder.
    cleanup = stage.parent / "remove.nsh"
    paths = sorted(stage.rglob("*"), reverse=True)
    with cleanup.open("w", encoding="utf-8") as f:
        for p in paths:
            rel = str(p.relative_to(stage)).replace("/", "\\")
            if not re.fullmatch(r"[a-zA-Z0-9_.\\ -]+", rel):
                raise SystemExit(f"Unsupported installation path {rel}")
            cmd = "Delete" if p.is_file() else "RMDir"
            f.write(f'{cmd} "$INSTDIR\\{rel}"\n')
    exe = os.environ.get("MAKENSIS", "makensis")
    flags = "/" if os.name == "nt" else "-"
    params = {
        "VERSION": VERSION,
        "STAGE": stage,
        "OUTPUT": out / (PREFIX + "-Setup-x64.exe"),
        "ICON": TAURI / "icons/icon.ico",
        "CLEANUP": cleanup,
    }
    subprocess.run(
        [
            exe,
            flags + "V2",
            *[flags + "D" + k + "=" + str(v) for k, v in params.items()],
            str(PACK / "windows/installer.nsi"),
        ],
        check=True,
    )


def deb(stage, out):
    folder = stage.parent / "deb"
    doc = folder / "usr/share/doc/gameroute"
    copy(stage / "GameRoute", folder / "usr/bin/gameroute-desktop")
    copy(stage / "cli/gameroute", folder / "usr/bin/gameroute")
    copy(
        TAURI / "icons/icon.png",
        folder / "usr/share/icons/hicolor/256x256/apps/dev.gameroute.desktop.png",
    )
    menu = folder / "usr/share/applications/dev.gameroute.desktop.desktop"
    copy(PACK / "linux/dev.gameroute.desktop.desktop", menu)
    subprocess.run(["desktop-file-validate", menu], check=True)
    for sub in ("docs", "notices"):
        shutil.copytree(stage / sub, doc / sub)
    for file in stage.glob("*.md"):
        copy(file, doc / file.name)
    (doc / "copyright").write_text(
        "GameRoute contributors\nDependency notices are included in the notices directory.\n"
    )
    size = sum(
        (p.stat().st_size + 1023) // 1024 for p in folder.rglob("*") if p.is_file()
    )
    control = folder / "DEBIAN/control"
    control.parent.mkdir()
    maintainer = (
        os.environ.get("DEB_MAINTAINER")
        or "GameRoute contributors <release@example.invalid>"
    )
    if "\n" in maintainer or "\r" in maintainer:
        raise SystemExit("DEB_MAINTAINER must fit on one line")
    control.write_text(
        f"""Package: gameroute
Version: {VERSION}
Architecture: amd64
Section: net
Priority: optional
Maintainer: {maintainer}
Installed-Size: {size}
Depends: libc6 (>= 2.34), libgcc-s1, libwebkit2gtk-4.1-0, libjavascriptcoregtk-4.1-0, libgtk-3-0t64 | libgtk-3-0, libglib2.0-0t64 | libglib2.0-0, libsoup-3.0-0, libcairo2, libdbus-1-3, libgdk-pixbuf-2.0-0
Description: Desktop and CLI network monitor for gamers
 Compare latency, jitter and ICMP probe loss across up to eight endpoints.
 Review earlier sessions in local SQLite history or try a loopback demo.
""",
        encoding="utf-8",
    )
    for p in folder.rglob("*"):
        p.chmod(0o755 if p.is_dir() or p.parent == folder / "usr/bin" else 0o644)
    folder.chmod(0o755)
    package = out / f"gameroute_{VERSION}_amd64.deb"
    subprocess.run(
        ["dpkg-deb", "--root-owner-group", "-Zxz", "-z6", "--build", folder, package],
        check=True,
    )
    check = stage.parent / "inspect"
    subprocess.run(["dpkg-deb", "-x", package, check], check=True)
    for src, dst in [
        ("GameRoute", "gameroute-desktop"),
        ("cli/gameroute", "gameroute"),
    ]:
        if (stage / src).read_bytes() != (check / "usr/bin" / dst).read_bytes():
            raise SystemExit(f"DEB payload mismatch: {dst}")


def binaries(args, scratch):
    win = args.kind == "windows"
    target = args.target or (
        "x86_64-pc-windows-msvc" if win else "x86_64-unknown-linux-gnu"
    )
    stage = scratch / "GameRoute"
    ext = ".exe" if win else ""
    desktop = (args.desktop_dir or TAURI / "target/release").resolve()
    cli = (args.cli_dir or ROOT / "target/release").resolve()
    copy(desktop / ("gameroute-desktop" + ext), stage / ("GameRoute" + ext))
    copy(cli / ("gameroute" + ext), stage / "cli" / ("gameroute" + ext))
    if win and ((desktop / "WebView2Loader.dll").exists() or target.endswith("-gnu")):
        copy(desktop / "WebView2Loader.dll", stage / "WebView2Loader.dll")
    for file in ["README.md", "CONTRIBUTING.md", "CHANGELOG.md"]:
        copy(ROOT / file, stage / file)
    for file in [
        "cli.md",
        "diagnostics.md",
        "diagnostics.png",
        "development.md",
        "releasing.md",
        "launch/demo.gif",
        "troubleshooting.md",
        "benchmarks.md",
        "benchmarks.csv",
        "monitor.png",
        "light.png",
    ]:
        copy(ROOT / "docs" / file, stage / "docs" / file)
    notices(stage, target)
    if win:
        zip_tree(stage, args.out / (PREFIX + "-Windows-x64.zip"), "GameRoute")
        setup(stage, args.out)
    else:
        with tarfile.open(args.out / (PREFIX + "-Linux-x64.tar.gz"), "w:gz") as archive:
            archive.add(stage, arcname="GameRoute")
        deb(stage, args.out)


def source(out, scratch):
    stage = scratch / "gameroute"
    # Include only project inputs. Avoid caches, local data, tooling and package outputs.
    for file in [
        "Cargo.lock",
        "Cargo.toml",
        "README.md",
        "CONTRIBUTING.md",
        "CHANGELOG.md",
        ".gitignore",
        "desktop/package.json",
        "desktop/package-lock.json",
        "desktop/index.html",
        "desktop/tsconfig.json",
        "desktop/playwright.config.ts",
        "desktop/vite.config.ts",
        "desktop/src-tauri/Cargo.toml",
        "desktop/src-tauri/Cargo.lock",
        "desktop/src-tauri/tauri.conf.json",
        "desktop/src-tauri/build.rs",
    ]:
        copy(ROOT / file, stage / file)
    if (ROOT / "LICENSE").is_file():
        copy(ROOT / "LICENSE", stage / "LICENSE")
    for sub in [
        ".github",
        "crates",
        "desktop/src",
        "desktop/src-tauri/src",
        "desktop/src-tauri/icons",
        "desktop/tests",
        "desktop/scripts",
        "docs",
        "packaging",
        "scripts",
    ]:
        shutil.copytree(
            ROOT / sub,
            stage / sub,
            ignore=shutil.ignore_patterns(
                "target",
                "__pycache__",
                "*.db*",
                "*.sqlite*",
                "*.log",
                "*.pyc",
                ".DS_Store",
                ".env*",
            ),
        )
    zip_tree(stage, out / (PREFIX + "-source.zip"), "gameroute")
    copy(APP / "preview/index.html", out / (PREFIX + "-preview.html"))
    zip_tree(ROOT / "docs/launch", out / (PREFIX + "-launch.zip"), "GameRoute-launch")


def checksums(out):
    names = [
        PREFIX + s
        for s in (
            "-Setup-x64.exe",
            "-Windows-x64.zip",
            "-Linux-x64.tar.gz",
            "-source.zip",
            "-preview.html",
            "-launch.zip",
        )
    ] + [f"gameroute_{VERSION}_amd64.deb"]
    actual = {p.name for p in out.iterdir() if p.name != "SHA256SUMS.txt"}
    if actual != set(names):
        raise SystemExit(
            f"Missing or unexpected release entries: {sorted(actual ^ set(names))}"
        )
    text = "".join(
        f"{sha256((out / n).read_bytes()).hexdigest()}  {n}\n" for n in sorted(names)
    )
    (out / "SHA256SUMS.txt").write_text(text, encoding="ascii", newline="\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "kind", choices=["linux", "windows", "source", "checksums", "version"]
    )
    parser.add_argument("--out", type=Path, default=ROOT / "release")
    parser.add_argument("--desktop-dir", type=Path)
    parser.add_argument("--cli-dir", type=Path)
    parser.add_argument("--target")
    args = parser.parse_args()
    check_versions()
    if args.kind == "version":
        print(VERSION)
    else:
        args.out = args.out.resolve()
        args.out.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="gameroute-package-") as path:
            if args.kind == "source":
                source(args.out, Path(path))
            elif args.kind == "checksums":
                checksums(args.out)
            else:
                binaries(args, Path(path))
