"""Validates every package entry and writes the index the `crust` command reads.

The index is the one file that has to be right: a malformed entry is a broken
`crust pkg add` for everyone. So nothing reaches `app/web/index.json` without
passing every check here, and CI runs this on each pull request that touches
`packages/`.

    python crustpack.store/tools/build_index.py --check    # validate only
    python crustpack.store/tools/build_index.py            # rewrite the index
    python crustpack.store/tools/build_index.py --online    # also fetch each README

`--check` fails if the committed index is not what the entries say it should
be, which is what stops the two drifting apart.
"""

import argparse
import datetime
import json
import pathlib
import re
import sys
import urllib.error
import urllib.request

try:
    import yaml
except ModuleNotFoundError:  # pragma: no cover - said once, clearly
    sys.exit("This needs PyYAML: python -m pip install pyyaml")

STORE = pathlib.Path(__file__).resolve().parent.parent
PACKAGES = STORE / "packages"
# The index lives beside the app's other static files, because `crust build
# web` copies everything in `app/web/` into the build. That is what makes the
# deploy one command with no glue around it.
INDEX = STORE / "app" / "web" / "index.json"

NAME = re.compile(r"^[a-z][a-z0-9_]*$")
# Enough of semver to sort by and to match what a user asks for. The build
# metadata after `+` is Flutter's build number, which Crust manifests allow.
VERSION = re.compile(r"^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+([0-9A-Za-z.-]+))?$")
FORGES = {
    "github.com": "https://raw.githubusercontent.com/{owner}/{repo}/{ref}/{path}",
    "gitlab.com": "https://gitlab.com/{owner}/{repo}/-/raw/{ref}/{path}",
    "codeberg.org": "https://codeberg.org/{owner}/{repo}/raw/{ref}/{path}",
}
# Names Crust itself uses, which an index entry must not shadow.
RESERVED = {"crust", "crust_cli", "crust_macros"}


class Problem(Exception):
    """Something wrong with one entry, said in a way its author can act on."""


def sort_key(version: str) -> tuple:
    """Newest first: numbers descending, and a release ahead of its pre-releases."""
    match = VERSION.match(version)
    major, minor, patch, pre, _build = match.groups()
    # A version with no pre-release part is the finished one, so it sorts
    # ahead of `1.0.0-rc.1`.
    return (-int(major), -int(minor), -int(patch), pre is not None, pre or "")


def parse_repository(url: str) -> tuple[str, str, str]:
    """Splits a repository URL into (host, owner, repo)."""
    cleaned = url.strip().removesuffix("/").removesuffix(".git")
    match = re.match(r"^https://([^/]+)/([^/]+)/([^/]+)$", cleaned)
    if not match:
        raise Problem(f"repository should look like https://github.com/owner/repo, not {url!r}")
    host, owner, repo = match.groups()
    if host not in FORGES:
        raise Problem(f"unknown forge {host!r}; it must be one of {', '.join(sorted(FORGES))}")
    return host, owner, repo


def readme_url(entry: dict, ref: str) -> str:
    host, owner, repo = parse_repository(entry["repository"])
    path = entry.get("readme", "README.md").lstrip("/")
    return FORGES[host].format(owner=owner, repo=repo, ref=ref, path=path)


def require(entry: dict, key: str, kind: type):
    if key not in entry:
        raise Problem(f"missing `{key}`")
    if not isinstance(entry[key], kind):
        raise Problem(f"`{key}` should be {kind.__name__}, not {type(entry[key]).__name__}")
    return entry[key]


def check(path: pathlib.Path) -> dict:
    """Turns one entry into its index record, or says what is wrong with it."""
    text = path.read_text(encoding="utf-8")
    entry = yaml.safe_load(text)
    if not isinstance(entry, dict):
        raise Problem("not a YAML mapping")

    known = {
        "name", "description", "repository", "license", "homepage",
        "tags", "readme", "branch", "sdk", "versions",
    }
    for key in entry:
        if key not in known:
            raise Problem(f"unknown key `{key}`; the ones that mean something are {', '.join(sorted(known))}")

    name = require(entry, "name", str)
    if not NAME.fullmatch(name):
        raise Problem(f"`{name}` is not a package name: lowercase letters, digits and underscores, starting with a letter")
    if name in RESERVED:
        raise Problem(f"`{name}` is the framework's own name and cannot be taken")
    if path.stem != name:
        raise Problem(f"the file is {path.name} but the package is `{name}`; it belongs in packages/{name}.yaml")

    description = require(entry, "description", str).strip()
    if not 10 <= len(description) <= 200:
        raise Problem(f"`description` is {len(description)} characters; it should be between 10 and 200")
    if description != description.strip() or "\n" in description:
        raise Problem("`description` should be one line")

    require(entry, "repository", str)
    parse_repository(entry["repository"])
    require(entry, "license", str)

    tags = entry.get("tags", [])
    if not isinstance(tags, list) or not all(isinstance(t, str) for t in tags):
        raise Problem("`tags` should be a list of words")
    if len(tags) > 8:
        raise Problem(f"{len(tags)} tags is more than anyone will read; keep it to 8")
    for tag in tags:
        if not re.fullmatch(r"[a-z0-9][a-z0-9-]*", tag):
            raise Problem(f"tag {tag!r} should be lowercase words joined by hyphens")

    sdk = entry.get("sdk", False)
    if not isinstance(sdk, bool):
        raise Problem("`sdk` is either true or false")

    versions = require(entry, "versions", list)
    if not versions:
        raise Problem("`versions` is empty; a package with no release cannot be added")
    seen = set()
    records = []
    for version in versions:
        if not isinstance(version, dict):
            raise Problem("each version is a mapping with `version` and `tag`")
        number = require(version, "version", str)
        if not VERSION.fullmatch(number):
            raise Problem(f"`{number}` is not a version: it should look like 1.2.3, 1.2.3+4 or 1.2.3-rc.1")
        if number in seen:
            raise Problem(f"version `{number}` is listed twice")
        seen.add(number)
        tag = version.get("tag")
        if sdk:
            if tag is not None:
                raise Problem("a package that ships with the SDK has no tag to check out")
        else:
            if not isinstance(tag, str) or not tag.strip():
                raise Problem(f"version `{number}` needs the `tag` Cargo should check out")
        records.append({"version": number, "tag": tag})

    records.sort(key=lambda r: sort_key(r["version"]))
    latest = records[0]
    # The README shown is the one from the release on show, so the page and
    # the version people install never disagree.
    ref = latest["tag"] or entry.get("branch", "main")

    record = {
        "name": name,
        "description": description,
        "repository": entry["repository"].removesuffix("/").removesuffix(".git"),
        "license": entry["license"],
        "tags": tags,
        "sdk": sdk,
        "latest": latest["version"],
        "versions": records,
        "readme_url": readme_url(entry, ref),
    }
    if "homepage" in entry:
        record["homepage"] = require(entry, "homepage", str)
    return record


def fetch_ok(url: str) -> str | None:
    """None when the URL is there, or why it is not."""
    request = urllib.request.Request(url, method="GET", headers={"User-Agent": "crustpack-index"})
    try:
        with urllib.request.urlopen(request, timeout=20) as response:
            if response.status != 200:
                return f"{response.status}"
            if not response.read(1):
                return "the file is empty"
        return None
    except urllib.error.HTTPError as error:
        return f"HTTP {error.code}"
    except Exception as error:  # noqa: BLE001 - any failure is the same to the caller
        return str(error)


def build(online: bool) -> tuple[dict, list[str]]:
    problems = []
    records = []
    for path in sorted(PACKAGES.glob("*.yaml")):
        try:
            record = check(path)
        except Problem as problem:
            problems.append(f"{path.name}: {problem}")
            continue
        except Exception as error:  # noqa: BLE001 - a broken YAML file lands here
            problems.append(f"{path.name}: could not be read ({error})")
            continue
        if online:
            why = fetch_ok(record["readme_url"])
            if why:
                problems.append(f"{path.name}: its README is not at {record['readme_url']} ({why})")
        records.append(record)

    records.sort(key=lambda r: r["name"])
    index = {
        "version": 1,
        "generated": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "packages": records,
    }
    return index, problems


def same_but_for_the_clock(a: dict, b: dict) -> bool:
    return {k: v for k, v in a.items() if k != "generated"} == {k: v for k, v in b.items() if k != "generated"}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true", help="validate and compare, but write nothing")
    parser.add_argument("--online", action="store_true", help="also check that each README is really there")
    args = parser.parse_args()

    index, problems = build(args.online)
    if problems:
        print(f"{len(problems)} problem{'s' if len(problems) != 1 else ''}:", file=sys.stderr)
        for problem in problems:
            print(f"  {problem}", file=sys.stderr)
        return 1

    text = json.dumps(index, indent=2) + "\n"
    if args.check:
        if not INDEX.is_file():
            print(f"{INDEX} has not been written yet; run this without --check", file=sys.stderr)
            return 1
        committed = json.loads(INDEX.read_text(encoding="utf-8"))
        if not same_but_for_the_clock(committed, index):
            print(
                f"{INDEX.relative_to(STORE.parent)} is not what packages/ says it should be.\n"
                "Run `python crustpack.store/tools/build_index.py` and commit the result.",
                file=sys.stderr,
            )
            return 1
        print(f"OK: {len(index['packages'])} package(s), and the index matches")
        return 0

    INDEX.parent.mkdir(parents=True, exist_ok=True)
    INDEX.write_text(text, encoding="utf-8")
    print(f"Wrote {INDEX.relative_to(STORE.parent)}: {len(index['packages'])} package(s)")
    for record in index["packages"]:
        print(f"  {record['name']} {record['latest']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
