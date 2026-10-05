"""Builds the site and serves it, for looking at it locally.

The build itself is `crust build web` and nothing else — the app's static
files live in `app/web/` (the index, the sign-in function, the hosting config)
and `crust build web` copies them into the build beside the WebAssembly. So:

    cd crustpack.store/app && crust build web

produces a folder that can be deployed as it is. **Nothing here is needed to
build or deploy the site**, and a host should run the line above rather than
this. What this adds is a local server with the right media type for `.wasm`,
and rebuilding the index first in case `packages/` has changed.

    python crustpack.store/tools/build_site.py           # build, then serve
    python crustpack.store/tools/build_site.py --no-serve

`app/web/index.json` is committed: it is what `crust pkg add` downloads, and it
has to be there whether or not anyone has built the page. CI checks it matches
`packages/`, so it only changes when a package does.
"""

import argparse
import functools
import http.server
import pathlib
import socketserver
import subprocess
import sys

STORE = pathlib.Path(__file__).resolve().parent.parent
APP = STORE / "app"
OUT = APP / "build" / "web"
ROOT = STORE.parent


def crust() -> str:
    """The `crust` command from this checkout, falling back to the PATH."""
    for candidate in [ROOT / "target" / "release" / "crust", ROOT / "target" / "debug" / "crust"]:
        for path in [candidate, candidate.with_suffix(".exe")]:
            if path.is_file():
                return str(path)
    return "crust"


def build() -> int:
    # The index is committed, so it only needs rewriting when a package has
    # changed. Doing it first means `crust build web` copies the new one in.
    index = subprocess.run([sys.executable, str(STORE / "tools" / "build_index.py")])
    if index.returncode != 0:
        return index.returncode

    print(f"\nBuilding {APP.relative_to(ROOT)} for the web...")
    result = subprocess.run([crust(), "build", "web"], cwd=APP)
    if result.returncode != 0:
        return result.returncode

    total = sum(f.stat().st_size for f in OUT.rglob("*") if f.is_file())
    print(f"\n{OUT.relative_to(ROOT)} is ready to deploy: {total / 1_048_576:.1f} MB")
    return 0


def serve(port: int) -> None:
    handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=str(OUT))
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
