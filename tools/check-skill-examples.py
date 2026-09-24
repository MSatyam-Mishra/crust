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
