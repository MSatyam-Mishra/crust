# Publishing a package

crustpack.store lists packages; it does not hold them. Publishing means
tagging a release in your own repository and adding a small YAML file here
that says where it is. Nothing is uploaded, and you keep the code.

## What you need

A Crust package — a folder with a `crust.yaml` and a `lib/lib.rs`, and no
`lib/main.rs`. `crust create --template package my_package` makes one.

```
crust_charts/
├── crust.yaml
├── lib/lib.rs
├── test/
├── README.md        ← this becomes the package's page
└── LICENSE
```

## 1. Fill in the manifest

Four fields beyond the usual, because the index asks for them:

```yaml
name: crust_charts
description: "Charts for Crust: line, bar and pie, drawn by the engine."
version: 0.2.1

repository: https://github.com/someone/crust_charts
license: MIT OR Apache-2.0
homepage: https://crust-charts.example    # optional
topics: [charts, dataviz]                 # optional; the store's tags

environment:
  rust: '>=1.80'

dependencies:
  crust:
    sdk: crust
```

`description` is what shows in `crust pkg search`, so say what the package is.
Ten to two hundred characters.

## 2. Run `crust pkg publish`

```sh
cd crust_charts
crust pkg publish
```

It checks everything the index will check, writes the `Cargo.toml` your
package has to commit, and prints the entry to submit.

**About that `Cargo.toml`.** Normally it is generated and git-ignored, because
it holds an absolute path to the SDK on your machine. That path is no use to
anyone who installs your package, and Cargo cannot build from a Git
dependency without a manifest — so a published package commits one that names
the framework by Git tag instead:

```toml
[dependencies]
crust = { git = "https://github.com/MSatyam-Mishra/crust.git", tag = "v0.1.0" }
```

That is what `crust pkg publish` writes. Commit it, and take
`/Cargo.toml` out of your `.gitignore`.

One thing it will refuse: a package that depends on another package shipping
inside the SDK, such as `shadcn_ui`. Cargo can reach the framework from a Git
URL but not a package nested inside its repository, so it would not build for
anyone who installed yours.

## 3. Tag the release

The tag is what Cargo checks out, so it has to exist before anyone can install
the package:

```sh
git add Cargo.toml
git commit -m "Release 0.2.1"
git tag v0.2.1
git push && git push --tags
```

## 4. Open a pull request

There are three ways, and they all end in the same pull request.

**Let the command do it.** Sign in once, then publish with `--submit`:

```sh
crust pkg login            # prints a code to enter on github.com
crust pkg publish --submit
```

It forks the index, commits `crustpack.store/packages/crust_charts.yaml` on a
branch and opens the request, then prints the link. The sign-in asks for the
`public_repo` scope — enough to fork a public repository and open a request
against it, and nothing else. The token is kept outside your project
(`%APPDATA%\crust` or `~/.config/crust`); `crust pkg logout` forgets it, and
revoking it properly is done at
[github.com/settings/applications](https://github.com/settings/applications).

**Let the site do it.** [crustpack.store/publish](https://crustpack.store) has
the same thing behind "Sign in with GitHub": paste what `crust pkg publish`
printed, and it opens the request.

**Or do it by hand.** Copy what `crust pkg publish` printed into
`crustpack.store/packages/crust_charts.yaml` in a fork of the Crust
repository, and open a pull request. Nothing about the index requires you to
sign in to anything.

Either way CI validates it and a person reads it.

For a new release of a package already listed, add the version to the top of
its `versions:` list — `--submit` does this for you, and says it is updating
rather than adding. Nothing else changes.

## What gets checked

Automatically, on every pull request:

- the file is named after the package, and the name is a valid one
- the description is one line of 10 to 200 characters
- the repository is a GitHub, GitLab or Codeberg URL
- there is a licence, and at least one version
- every version has a tag, and no version is listed twice
- with `--online`, that the README is really at the tag you gave

By a person, before merging: that the repository is what the entry says it is,
that the package builds, and that it is a Crust package rather than something
that wandered in.

## Names

First come, first served, and a name cannot be taken twice. `crust`,
`crust_cli` and `crust_macros` are the framework's own and are reserved. If
you want a name that is already listed, ask its owner.

## Taking a package down

Open a pull request removing its file. Anyone whose `crust.yaml` already names
it keeps building — the Git URL and tag are in their manifest, not here — but
it stops showing in search and `crust pkg add` will no longer find it.

If you delete the repository itself, everyone depending on it breaks. Prefer
archiving it and leaving the tags in place.
