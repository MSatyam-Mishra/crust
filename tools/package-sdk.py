"""Packages the Crust SDK for release.

Makes the archive someone downloads, unpacks, and puts on their PATH — the
same shape Flutter ships: a `crust` folder with `bin/` in it, and the framework
beside it. The `crust` binary for this platform goes in, already built, so the
first command they run is instant.

    python tools/package-sdk.py                 # for this platform
    python tools/package-sdk.py --out dist      # somewhere else

Windows and macOS get a `.zip`, Linux a `.tar.xz`. Each archive is built for
the platform it is made on: the binary inside it cannot be cross-compiled
here, which is what .github/workflows/release.yml uses three runners for.
"""

import argparse
import hashlib
import pathlib
import platform
import shutil
import subprocess
import sys
import tarfile
import tomllib
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent

# What a released SDK holds. Everything else — build outputs, the extensions,
# the vendored theme, node_modules — stays behind.
INCLUDE_DIRS = ["bin", "crates", "packages", "skills", "tools", "examples"]
INCLUDE_FILES = [
    "README.md", "LICENSE", "LICENSE-MIT", "LICENSE-APACHE",
    "AGENTS.md", "CLAUDE.md", "Cargo.toml", "Cargo.lock", ".gitignore",
]
SKIP_DIRS = {"target", "node_modules", "build", ".git", ".crust", ".dart_tool", "cache", "__pycache__"}
SKIP_SUFFIXES = {".vsix", ".pyc", ".log"}


def version() -> str:
    with (ROOT / "Cargo.toml").open("rb") as f:
        return tomllib.load(f)["workspace"]["package"]["version"]


def host() -> tuple[str, str]:
    """The name this platform goes by, and the archive it expects."""
    system = platform.system()
    if system == "Windows":
        return "windows", "zip"
    if system == "Darwin":
        return "macos", "zip"
    return "linux", "tar.xz"


def build_cli() -> pathlib.Path:
    print("Building the crust command...")
    subprocess.run(["cargo", "build", "--release", "-p", "crust_cli"], cwd=ROOT, check=True)
    exe = "crust" + (".exe" if platform.system() == "Windows" else "")
    built = ROOT / "target" / "release" / exe
    if not built.is_file():
        sys.exit(f"cargo did not leave {built}")
    return built


def wanted(path: pathlib.Path) -> bool:
    if any(part in SKIP_DIRS for part in path.parts):
        return False
    if path.suffix in SKIP_SUFFIXES:
        return False
    # `crust pkg get` writes a Cargo.toml full of absolute paths to wherever
    # the SDK happened to be at the time. Building or testing a package before
    # packaging leaves one behind; shipping it would point every install at a
    # build machine. The manifest beside it is the real source, and the
    # command regenerates the toml on first use.
    if path.name in {"Cargo.toml", "Cargo.lock"} and (ROOT / path.parent / "crust.yaml").is_file():
        return False
    return True


def stage(into: pathlib.Path, cli: pathlib.Path) -> pathlib.Path:
    """Lays the SDK out as it will be unpacked."""
    sdk = into / "crust"
    shutil.rmtree(sdk, ignore_errors=True)
    sdk.mkdir(parents=True)

    for name in INCLUDE_DIRS:
        source = ROOT / name
        if not source.is_dir():
            continue
        for path in source.rglob("*"):
            if not path.is_file() or not wanted(path.relative_to(ROOT)):
                continue
            target = sdk / path.relative_to(ROOT)
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, target)
    for name in INCLUDE_FILES:
        if (ROOT / name).is_file():
            shutil.copyfile(ROOT / name, sdk / name)

    # The command, already built, so nothing has to compile before the first
    # `crust doctor`. The launcher rebuilds it if the sources are ever newer.
    cache = sdk / "bin" / "cache"
    cache.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(cli, cache / cli.name)
    (cache / cli.name).chmod(0o755)
    (sdk / "bin" / "crust").chmod(0o755)

    (sdk / "VERSION").write_text(f"{version()}\n", encoding="utf-8")
    (sdk / "INSTALL.md").write_text(install_notes(), encoding="utf-8")
    return sdk


def install_notes() -> str:
    return f"""# Installing Crust {version()}

This folder is the SDK. Nothing is copied anywhere else: put it where you want
it to live, add its `bin` folder to your `PATH`, and that is the install.

## The folder to add

| System | Add this |
|---|---|
| Windows | `C:\\path\\to\\crust\\bin` |
| macOS, Linux | `/path/to/crust/bin` |

### Windows

```powershell
[Environment]::SetEnvironmentVariable(
    "Path", $env:Path + ";C:\\path\\to\\crust\\bin", "User")
```

Then open a new terminal. (Or: Settings -> System -> About -> Advanced system
settings -> Environment Variables -> Path -> New.)

### macOS and Linux

```sh
echo 'export PATH="$PATH:/path/to/crust/bin"' >> ~/.zshrc    # or ~/.bashrc
source ~/.zshrc
chmod +x /path/to/crust/bin/crust                            # if it is not already
```

On fish: `fish_add_path /path/to/crust/bin`.

## Checking it

```sh
crust --version
crust doctor
```

`crust doctor` says what is installed and what is missing. Crust brings its own
Rust if the machine has none — into `bin/cache/rust` inside this folder,
touching nothing else on the system. A Rust already installed is used as it is.

## Your first app

```sh
crust create my_app
cd my_app
crust run
```

Everything else is in README.md, and AI agents should start at
`skills/crust/SKILL.md`.
"""


def archive(sdk: pathlib.Path, out: pathlib.Path, name: str, kind: str) -> pathlib.Path:
    out.mkdir(parents=True, exist_ok=True)
    if kind == "zip":
        path = out / f"{name}.zip"
        with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
            for file in sorted(sdk.rglob("*")):
                if file.is_file():
                    z.write(file, file.relative_to(sdk.parent))
    else:
        path = out / f"{name}.tar.xz"
        with tarfile.open(path, "w:xz") as t:
            # `crust/...` inside, so unpacking makes one folder.
            t.add(sdk, arcname="crust")
    return path


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", default="dist", help="where to write the archive (default: dist/)")
    args = parser.parse_args()

    system, kind = host()
    cli = build_cli()
    staging = ROOT / "target" / "sdk-staging"
    sdk = stage(staging, cli)

    files = sum(1 for p in sdk.rglob("*") if p.is_file())
    name = f"crust_{system}_{version()}"
    path = archive(sdk, (ROOT / args.out).resolve(), name, kind)
    digest = hashlib.sha256(path.read_bytes()).hexdigest()

    print(f"\n{path}")
    print(f"  {files} files, {path.stat().st_size / (1024 * 1024):.1f} MB")
    print(f"  sha256 {digest}")
    print("\nUnpack it, add its bin folder to PATH, and run `crust doctor`.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
