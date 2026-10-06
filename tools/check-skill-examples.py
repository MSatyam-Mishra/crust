"""Compiles every example the skills hand to an agent.

An agent copies what the documentation shows it, so what the documentation
shows has to compile. This builds each file in `skills/crust/examples/` as its
own binary against the framework in this repository, and reports what fails.

    python tools/check-skill-examples.py            # check them
    python tools/check-skill-examples.py --keep     # and leave the crate behind

The crate it builds in is reused between runs, so only what changed is rebuilt.
"""

import argparse
import pathlib
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
EXAMPLES = ROOT / "skills" / "crust" / "examples"
BUILD = ROOT / "target" / "skill-examples"


def crust_path() -> str:
    return str(ROOT / "crates" / "crust").replace("\\", "/")


def shadcn_path() -> str:
    """The design-system package, which the shadcn example is written against."""
    return str(ROOT / "packages" / "ui" / "shadcn").replace("\\", "/")


def ensure_shadcn_manifest() -> None:
    """Generates `packages/ui/shadcn/Cargo.toml`, which the shadcn example needs.

    That file is produced from `crust.yaml` and git-ignored, because it holds
    an absolute path to the SDK on whatever machine wrote it. So it exists on a
    machine that has built the package and *not* on a fresh checkout — which is
    every CI runner. Cargo cannot resolve a path dependency without it, and the
    error it gives ("failed to read ...Cargo.toml") says nothing about why.
    """
    package = ROOT / "packages" / "ui" / "shadcn"
    if not (package / "crust.yaml").is_file() or (package / "Cargo.toml").is_file():
        return

    print("Generating the shadcn_ui manifest, which the example depends on...")
    crust = ROOT / "target" / "release" / "crust"
    for candidate in [crust, crust.with_suffix(".exe"), ROOT / "target" / "debug" / "crust",
                      (ROOT / "target" / "debug" / "crust").with_suffix(".exe")]:
        if candidate.is_file():
            subprocess.run([str(candidate), "pkg", "get"], cwd=package, check=True)
            return
    # No `crust` built yet, so build the one thing that can write the manifest.
    subprocess.run(["cargo", "build", "--quiet", "-p", "crust_cli"], cwd=ROOT, check=True)
    built = ROOT / "target" / "debug" / "crust"
    built = built if built.is_file() else built.with_suffix(".exe")
    subprocess.run([str(built), "pkg", "get"], cwd=package, check=True)


def prepare() -> list[pathlib.Path]:
    """Writes a crate whose binaries are the example files."""
    examples = sorted(EXAMPLES.glob("*.rs"))
    if not examples:
        sys.exit(f"no examples in {EXAMPLES}")

    (BUILD / "src" / "bin").mkdir(parents=True, exist_ok=True)
    for path in examples:
        shutil.copyfile(path, BUILD / "src" / "bin" / path.name)
    # Anything left from an example that has since been deleted.
    for stale in (BUILD / "src" / "bin").glob("*.rs"):
        if stale.name not in {p.name for p in examples}:
            stale.unlink()

    (BUILD / "src" / "lib.rs").write_text("", encoding="utf-8")
    (BUILD / "Cargo.toml").write_text(
        "# Written by tools/check-skill-examples.py.\n"
        '[package]\nname = "skill_examples"\nversion = "0.0.0"\nedition = "2021"\npublish = false\n\n'
        f'[dependencies]\ncrust = {{ path = "{crust_path()}" }}\n'
        f'shadcn_ui = {{ path = "{shadcn_path()}" }}\n\n'
        "[workspace]\n",
        encoding="utf-8",
    )
    return examples


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--keep", action="store_true", help="leave the generated crate in place")
    args = parser.parse_args()

    ensure_shadcn_manifest()
    examples = prepare()
    print(f"Checking {len(examples)} examples: {', '.join(p.stem for p in examples)}")
    result = subprocess.run(
        ["cargo", "check", "--quiet", "--manifest-path", str(BUILD / "Cargo.toml")],
        cwd=ROOT,
    )
    if not args.keep and result.returncode == 0:
        # Keep the target directory: it is what makes the next run quick.
        for name in ["src", "Cargo.toml", "Cargo.lock"]:
            path = BUILD / name
            shutil.rmtree(path, ignore_errors=True) if path.is_dir() else path.unlink(missing_ok=True)

    if result.returncode == 0:
        print("OK: every example compiles")
    else:
        print("FAILED: the examples above do not compile - fix them before shipping the skill")
    return result.returncode


if __name__ == "__main__":
    sys.exit(main())
