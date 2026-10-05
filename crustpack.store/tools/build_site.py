"""Builds the site: the Crust app, compiled to WebAssembly, plus the index.

The site is a Crust app — the same widgets and the same renderer an app on a
phone uses — so building it is `crust build web`, and this copies what that
produces into `site/` beside the index the app reads.

    python crustpack.store/tools/build_site.py           # build, then serve
    python crustpack.store/tools/build_site.py --no-serve

Only `site/index.json` is committed: it is what `crust pkg add` downloads, and
it has to be there whether or not anyone has built the page. The WebAssembly
is built by CI and published from there.
"""

import argparse
import functools
import http.server
import pathlib
import shutil
import socketserver
import subprocess
import sys

STORE = pathlib.Path(__file__).resolve().parent.parent
APP = STORE / "app"
SITE = STORE / "site"
ROOT = STORE.parent

# What `crust build web` leaves behind, and what the page needs to run.
BUILT = ["index.html", "app.js", "app_bg.wasm"]

# Committed beside the sources and copied into the folder that gets deployed,
# because that folder is not in git.
ALONGSIDE = ["vercel.json"]

# Vercel looks for serverless functions in `api/` at the root of whatever is
# deployed, and what gets deployed is `site/` — so the function has to be
# copied in beside the page. There is one: the sign-in proxy.
FOLDERS = ["api"]


def crust() -> str:
    """The `crust` command from this checkout, falling back to the PATH."""
    for candidate in [ROOT / "target" / "release" / "crust", ROOT / "target" / "debug" / "crust"]:
        for path in [candidate, candidate.with_suffix(".exe")]:
            if path.is_file():
                return str(path)
    return "crust"


def build() -> int:
    print(f"Building {APP.relative_to(ROOT)} for the web...")
    result = subprocess.run([crust(), "build", "web"], cwd=APP)
    if result.returncode != 0:
        return result.returncode

    out = APP / "build" / "web"
    SITE.mkdir(parents=True, exist_ok=True)
    for name in BUILT:
        source = out / name
        if not source.is_file():
            sys.exit(f"crust build web did not produce {name}")
        shutil.copyfile(source, SITE / name)
    # Anything else it produced — assets a project bundles — comes too.
    for entry in out.iterdir():
        if entry.name in BUILT:
            continue
        target = SITE / entry.name
        if entry.is_dir():
            shutil.rmtree(target, ignore_errors=True)
            shutil.copytree(entry, target)
        else:
            shutil.copyfile(entry, target)

    for name in ALONGSIDE:
        source = STORE / name
        if source.is_file():
            shutil.copyfile(source, SITE / name)

    for name in FOLDERS:
        source = STORE / name
        if source.is_dir():
            target = SITE / name
            shutil.rmtree(target, ignore_errors=True)
            shutil.copytree(source, target)

    print("Writing the index...")
    index = subprocess.run([sys.executable, str(STORE / "tools" / "build_index.py")])
    if index.returncode != 0:
        return index.returncode

    total = sum(f.stat().st_size for f in SITE.rglob("*") if f.is_file())
    print(f"\n{SITE.relative_to(ROOT)} is ready: {total / 1_048_576:.1f} MB")
    return 0


def serve(port: int) -> None:
    handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=str(SITE))
    # WebAssembly needs its media type; Python knows it, but not everywhere.
    handler.extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".wasm": "application/wasm"}
    with socketserver.TCPServer(("127.0.0.1", port), handler) as server:
        print(f"\nServing http://localhost:{port} — Ctrl+C to stop")
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            print()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--no-serve", action="store_true", help="build and stop")
    parser.add_argument("--port", type=int, default=8000)
    args = parser.parse_args()

    code = build()
    if code != 0 or args.no_serve:
        return code
    serve(args.port)
    return 0


if __name__ == "__main__":
    sys.exit(main())
