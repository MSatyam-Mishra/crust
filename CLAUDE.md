# Crust

A Flutter-style UI framework for Rust. See [AGENTS.md](AGENTS.md) for how this
repository is laid out and what to run before calling a change done, and
[HANDOFF.md](HANDOFF.md) for where the project currently stands — what was
built recently, what is uncommitted, the known gaps, and the mistakes that
have already cost someone an afternoon.

**Writing Crust code?** Read [`skills/crust/SKILL.md`](skills/crust/SKILL.md)
first — the model, a complete app, and the rules that are easy to get wrong —
then the reference file for whatever the task touches:

| Task | File |
|---|---|
| Which widget, and what it can do | [skills/crust/references/widgets.md](skills/crust/references/widgets.md) |
| State, animation, futures, HTTP, navigation | [skills/crust/references/state-and-async.md](skills/crust/references/state-and-async.md) |
| Android, iOS, web, desktop, assets, fonts | [skills/crust/references/platforms.md](skills/crust/references/platforms.md) |
| Tests, pixels, the debug tools | [skills/crust/references/testing.md](skills/crust/references/testing.md) |
| The `crust` command | [skills/crust/references/cli.md](skills/crust/references/cli.md) |
| `flutter!` and `swift!` | [skills/crust/references/flutter-and-swiftui-syntax.md](skills/crust/references/flutter-and-swiftui-syntax.md) |
| Porting a Flutter app | [skills/crust/references/flutter-to-crust.md](skills/crust/references/flutter-to-crust.md) |
| It will not compile, or it looks wrong | [skills/crust/references/troubleshooting.md](skills/crust/references/troubleshooting.md) |

Complete, compiling programs are in [skills/crust/examples/](skills/crust/examples/).
