"""Writes website/lib/logos.rs from Simple Icons' published path data.

Simple Icons is CC0, so the *data* carries no restriction. The marks themselves
are each company's trademark; using them to say which platform a card is about
is nominative use, which is what every framework's site does.
"""
import json
import pathlib
import re
import urllib.request

WANTED = [
    ("WINDOWS", "windows", "Windows"),
    ("APPLE", "apple", "macOS and iOS"),
    ("ANDROID", "android", "Android"),
    ("LINUX", "linux", "Linux"),
    ("CHROME", "googlechrome", "the browser"),
    ("RUST", "rust", "Rust itself"),
]

url = "https://api.iconify.design/simple-icons.json?icons=" + ",".join(n for _, n, _ in WANTED)
# The API refuses the default Python user agent.
request = urllib.request.Request(url, headers={"User-Agent": "crust-logos/1.0"})
data = json.load(urllib.request.urlopen(request, timeout=60))

out = [
    "//! Platform logos, from Simple Icons.",
    "//!",
    "//! These are the real outlines, not shapes drawn to resemble them. An",
    "//! approximated logo looks approximated, and a page full of them looks",
    "//! careless — which is exactly how the hand-drawn ones looked.",
    "//!",
    "//! The path data comes from [Simple Icons](https://simpleicons.org), which",
    "//! is CC0, so the data itself carries no condition. The marks are each",
    "//! company's trademark; using one to say which platform a card is about is",
    "//! nominative use, the same as every other framework's site.",
    "//!",
    "//! Regenerate with `python tools/logos.py` if a mark changes.",
    "",
    "use crust::widgets::IconData;",
    "",
]

for const, name, what in WANTED:
    body = data["icons"][name]["body"]
    path = re.search(r'd="([^"]+)"', body).group(1)
    out.append(f"/// {what}.")
    # One string, however long. Rust does not join adjacent literals, and a
    # generated file is read by a diff more often than by a person.
    out.append(f'#[rustfmt::skip]')
    out.append(f'pub const {const}: IconData = IconData::svg("{path}");')
    out.append("")

out.append("/// Every logo, for the gallery in the documentation.")
out.append("pub const ALL: &[(&str, IconData)] = &[")
for const, _, _ in WANTED:
    out.append(f'    ("{const}", {const}),')
out.append("];")
out.append("")

target = pathlib.Path("website/lib/logos.rs")
target.write_text("\n".join(out), encoding="utf-8")
print(f"wrote {target} with {len(WANTED)} logos")
