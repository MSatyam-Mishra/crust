# crustpack.store

The package index for Crust — what pub.dev is to Flutter, and what this folder
is to `crust pkg add`.

**It holds no code.** A package lives in its author's own Git repository and
stays there. All that is here is a small YAML file per package saying where
that repository is and which tags are releases. The site reads the package's
README straight from the repository, and `crust pkg add` turns a name into a
Git dependency and puts it in your `crust.yaml`.

```sh
crust pkg search charts        # ask the index what there is
crust pkg info crust_charts    # what it is, who wrote it, how to add it
crust pkg add crust_charts     # writes the git entry and fetches it
```

That last one puts this in your `crust.yaml`:

```yaml
dependencies:
  crust_charts:
    git: https://github.com/someone/crust_charts.git
    tag: v0.2.1
```

and nothing else changes: the package is built from source like every other
dependency, by Cargo, from the repository its author controls.

## Why an index instead of a server

Uploading code to a registry means running one: storage, accounts, moderation,
a bill, and a single machine everyone's builds depend on. Git already solves
the hard parts — versions are tags, ownership is the repository, and the code
is already hosted. So this is an index, not a store of packages: a directory
you can read in a text editor, review in a pull request, and fetch with one
HTTP GET.

It also means nothing here can go down in a way that breaks a build. The
worst a bad index can do is fail to tell you where a package is; your
`crust.yaml` already holds the Git URL and tag, so `crust pkg get` never
touches this index at all.

## The site is a Crust app

Not a page with some JavaScript on it — a Crust app, compiled to WebAssembly,
drawing into a canvas with the same widgets and the same renderer an app on a
phone uses. It is built with [`shadcn_ui`](../packages/ui/shadcn), the design
system this index's first package happens to be.

![The index](doc/site-light.png)

That includes the READMEs. A package's README is fetched from its own
repository and turned into `Text`, `Container` and `Table` widgets rather than
into HTML — so there is no HTML anywhere for someone else's README to inject
into. The worst a hostile one can do is look odd.

```sh
python crustpack.store/tools/build_site.py     # build it, then serve it
cd crustpack.store/app && crust run            # or run it in a window
```

## What is in here

```
crustpack.store/
├── packages/           one YAML file per package — the index itself
├── app/                the site, as a Crust app
│   ├── lib/main.rs     the pages
│   ├── lib/index.rs    the index, and the two requests it makes
│   └── lib/markdown.rs Markdown, rendered as widgets
├── site/               what gets published (only index.json is committed)
├── tools/              the validator, the index builder and the site build
├── TEMPLATE.yaml       copy this to add a package
└── PUBLISHING.md       how to publish one
```

## Adding a package

The short version: put your package on GitHub, tag a release, copy
[`TEMPLATE.yaml`](TEMPLATE.yaml) to `packages/<your_package>.yaml`, and open a
pull request. `crust pkg publish` in your package folder prints the exact file
to paste.

[PUBLISHING.md](PUBLISHING.md) has the long version, including the one thing
that catches people out: a published package commits its `Cargo.toml`, because
Cargo needs one to build from Git and yours is normally generated and ignored.

## Checking the index

```sh
python crustpack.store/tools/build_index.py --check      # validate, change nothing
python crustpack.store/tools/build_index.py              # rewrite site/index.json
python crustpack.store/tools/build_index.py --online     # also check the links resolve
python crustpack.store/tools/test_build_index.py         # the validator's own tests
```

CI runs the first of those on every pull request that touches `packages/`, so
a malformed entry is caught before it reaches anyone's `crust pkg add`.

## Running the site

```sh
python crustpack.store/tools/build_site.py
```

That compiles the app to WebAssembly, puts it in `site/` beside the index, and
serves <http://localhost:8000>. Only `site/index.json` is committed — it is
what `crust pkg add` downloads, so it has to be there whether or not anyone
has built the page; CI builds the rest.

`cd crustpack.store/app && crust run` opens the same app in a window instead,
which is the quicker way to work on it.

### What it cannot do yet

* **Deep links.** Opening a package is in-app navigation, not a URL, so a
  package page cannot be linked to. It needs the page's own address, which
  Crust does not hand an app yet.
* **Links in a README are not clickable** — they are coloured and underlined,
  but there is no way to open a URL from a Crust app yet.
* **Reference-style links** (`[text][ref]` with the target defined further
  down) render as the text they were written as. Inline links work.

## Where the command looks

`crust pkg add` fetches `site/index.json` from this repository over HTTPS and
keeps it for an hour. Point it somewhere else — a fork, a company's own index,
a file on disk — with `CRUSTPACK_REGISTRY`:

```sh
export CRUSTPACK_REGISTRY=https://crustpack.store/index.json
export CRUSTPACK_REGISTRY=file:///srv/our-packages/index.json
```
