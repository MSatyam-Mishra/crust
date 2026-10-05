# The `crust` command

Use these rather than `cargo`: they regenerate `Cargo.toml` from `crust.yaml`
first. `crust cargo <args>` is the way through to cargo itself.

## Starting something

```sh
crust create my_app                     # asks what kind of project to make
crust create my_app -t skeleton         # app | empty | skeleton | game | package | plugin | wear | tv
crust create my_app --syntax rust       # rust | flutter | swift
crust create my_app --platforms android,web
crust create . --platforms ios          # add a missing platform folder to a project
```

## Running it

```sh
crust run                               # this machine
crust run --release                     # optimized
crust run -d emulator-5554              # a device, an emulator, or `chrome`
crust run --watch                       # rebuild and restart on every save
crust devices                           # what is available
crust emulators --launch Pixel_7        # start an Android emulator
crust logs                              # stream a device's log
crust screenshot                        # save one from a device
```

While it runs, single keys drive it: `r` reload, `R` restart, `p` debug paint,
`i` inspector, `f` frame statistics, `q` quit. See
[testing.md](testing.md#while-the-app-is-running).

## Dependencies

```sh
crust pkg get                           # resolve crust.yaml, fetch, write Cargo.toml
crust pkg add rand                      # newest version
crust pkg add serde:^1.0 --dev
crust pkg remove rand
crust pkg upgrade                       # newest the constraints allow
crust pkg upgrade --major-versions      # raise the constraints too
crust pkg outdated
crust pkg deps                          # the tree

crust pkg search charts                 # crustpack.store, the package index
crust pkg info crust_charts
crust pkg publish                       # get a package ready to be listed
crust pkg publish --submit              # ...and open the pull request that lists it

crust pkg login                         # sign in to GitHub, for --submit
crust pkg whoami
crust pkg logout
```

`crust pkg publish` checks everything the index checks, writes the portable
`Cargo.toml` a published package has to commit, and prints the entry to add to
`crustpack.store/packages/`. `--submit` goes further: it forks the index,
commits that entry on a branch and opens the pull request, so publishing is one
command rather than a trip through a web form.

That needs `crust pkg login` first, which signs in through GitHub's device flow
— it prints a code, you enter it on github.com, and the token is kept outside
your project. It asks for the `public_repo` scope, which is enough to fork a
public repository and open a request against it and nothing else. `CRUSTPACK_TOKEN`
overrides the stored one, which is what CI should use.

`crust pkg add <name>` looks in three places, in order, and says which one it
used:

1. **The packages this SDK ships** (`packages/`), written as `sdk: crust`.
2. **[crustpack.store](../../../crustpack.store)**, written as a `git:` entry
   pinned to the release's tag.
3. **crates.io**, written as a version.

Asking for a version by name (`crust pkg add rand:^0.8.5`) skips the first two,
so a crate is always reachable. `CRUSTPACK_REGISTRY` points the command at a
different index — a fork, a company's own, or a `file://` path.

Dependencies are ordinary crates, written Dart-style in `crust.yaml`:

```yaml
dependencies:
  crust:
    sdk: crust
  rand: ^0.8.5
  my_widgets:
    path: ../my_widgets
  some_crate:
    git: https://github.com/someone/some_crate
```

## Checking it

```sh
crust test                              # test/*.rs and unit tests
crust analyze                           # clippy, plus crust.yaml and platform checks
crust analyze --machine                 # JSON, for tooling
crust format                            # rustfmt over lib/ and test/
crust format --check                    # is it formatted?
crust doctor                            # what is installed, what is missing
```

## Building it

```sh
crust build windows | macos | linux
crust build apk [--split-per-abi]       # signed APK(s) in build/android/
crust build appbundle                   # .aab for Google Play
crust build ios                         # an .app (on a Mac)
crust build web                         # build/web/
crust build --debug                     # without optimization
```

## The rest

```sh
crust icons image.png                   # regenerate every platform's icons from one PNG
crust clean                             # remove build outputs
crust config --android-sdk <dir>        # remember where a tool is
crust upgrade                           # update the SDK and reinstall the CLI
crust rust                              # which Rust is in use, and where
crust rust install | update             # the toolchain the SDK carries
crust cargo <args>                      # cargo, from that toolchain
crust completion bash|zsh|fish|powershell
```

Crust brings its own Rust if the machine has none — into `bin/cache/rust`
inside the SDK, touching nothing else. A Rust already installed is used as it
is.
