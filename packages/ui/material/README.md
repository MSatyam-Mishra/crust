# material_ui

Material Design for Crust.

**This folder is empty on purpose.** Material is already in the framework, at
[`crates/crust/src/material`](../../../crates/crust/src/material), and reached
with `use crust::material::*;` — `MaterialApp`, `Scaffold`, `AppBar`,
`ElevatedButton`, `TextField`, `DataTable`, `Card`, the lot.

It lives in the framework for historical reasons: Crust started as a
Flutter-shaped framework, and Material came with that shape. Now that a Crust
app can pick its design system, Material belongs beside the others rather than
inside the engine. Moving it here is a breaking change for every app that
imports `crust::material`, so it waits for a version that is allowed to make
one.

Until then:

```rust
use crust::material::*;   // Material
use shadcn_ui::*;         // shadcn/ui
```

Import one or the other in a file, not both — they both define `Theme`,
`Card`, `Checkbox` and `Switch`, and two glob imports of the same name is an
error the moment you use it.
