# Packages

Libraries that ship with the Crust SDK, the way Flutter ships `flutter_test`
and `flutter_localizations` beside the framework. Depend on one by name:

```yaml
dependencies:
  crust:
    sdk: crust
  shadcn_ui:
    sdk: crust
```

or let the command write it:

```sh
crust pkg add shadcn_ui
```

`sdk: crust` means "a package this SDK carries". The `crust` command looks
under this folder for a `crust.yaml` with that name, wherever it sits, so the
folder does not have to be called what the package is — and a package the SDK
ships is preferred over a crates.io crate of the same name. Ask for a version
by name (`crust pkg add shadcn_ui:^0.1.0`) to get the published one instead.

## ui/

Design systems. Each one is a complete set of components — pick one and import
it instead of `crust::material`.

| Package | Folder | What it is |
|---|---|---|
| [`shadcn_ui`](ui/shadcn) | `ui/shadcn` | [shadcn/ui](https://ui.shadcn.com) — its tokens, sizes and components, drawn by Crust |
| `material_ui` | [`ui/material`](ui/material) | Material Design. Already in the framework as `crust::material`; this folder is where it moves to |
| `cupertino_ui` | [`ui/cupertino`](ui/cupertino) | Apple's design language. Not built yet |
