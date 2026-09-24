# Skills

What an AI agent needs in order to write Crust code that compiles.

```
skills/
└── crust/
    ├── SKILL.md            start here: the model, the rules, a whole app
    ├── references/         one file per area, loaded when it is needed
    │   ├── widgets.md
    │   ├── state-and-async.md
    │   ├── platforms.md
    │   ├── testing.md
    │   ├── cli.md
    │   ├── flutter-and-swiftui-syntax.md
    │   ├── flutter-to-crust.md
    │   └── troubleshooting.md
    └── examples/           complete programs, every one of them compiled
```

`SKILL.md` carries YAML frontmatter with a `name` and a `description`, which is
the [Agent Skills](https://code.claude.com/docs/en/skills) format. It is plain
Markdown, so anything that can read a file can use it.

## Using it

| Agent | How it finds this |
|---|---|
| **Claude Code** | `CLAUDE.md` in the repository root points here, and `skills/crust/SKILL.md` loads as a skill. Copy `skills/crust/` into `~/.claude/skills/` to have it in every project. |
| **Codex, and anything reading `AGENTS.md`** | `AGENTS.md` in the root points here. |
| **Cursor** | `.cursor/rules/crust.mdc` points here, and applies in any Crust project. |
| **GitHub Copilot** | `.github/copilot-instructions.md` points here. |
| **Anything else** | Paste `skills/crust/SKILL.md` into the context, and the reference files when the work needs them. |

Each entry point is a few lines that say "read `skills/crust/SKILL.md`", so
there is one copy of the content and no chance of them drifting apart.

## Keeping it true

Documentation an agent copies from has to compile, so the examples are built
against the framework in this repository:

```sh
python tools/check-skill-examples.py
```

`examples/api_tour.rs` exists only for that: it calls every API the reference
files mention, so a renamed method fails the check instead of misleading
someone months later.
