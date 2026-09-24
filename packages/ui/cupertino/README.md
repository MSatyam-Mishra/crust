# cupertino_ui

Apple's design language for Crust — `CupertinoButton`, `CupertinoTextField`,
`CupertinoNavigationBar`, the sliding page transition, the picker wheel.

**This folder is empty: it has not been built yet.** It is here so the shape
of the SDK says what is planned.

What it will need, roughly in order:

* The **tokens**: `systemBlue` and the rest of the semantic colours in both
  appearances, the San Francisco type scale, and the 8-point corner radii.
* **Buttons and controls**: `CupertinoButton` (filled, tinted, plain),
  `CupertinoSwitch`, `CupertinoSlider`, `CupertinoSegmentedControl`.
* **Navigation**: `CupertinoPageScaffold`, `CupertinoNavigationBar` with the
  large-title collapse, and the interactive back-swipe, which needs a gesture
  that can drive a route transition.
* **Lists**: `CupertinoListSection` and `CupertinoListTile`, the inset grouped
  style that most of iOS Settings is made of.
* **Overlays**: action sheets, alerts and the date picker — all of which need
  the overlay layer that [`shadcn_ui`](../shadcn) is waiting on too.

If you want to start it, [`ui/shadcn`](../shadcn) is the worked example: a
`Theme` in a `Provider`, one widget per component, and tests that read pixels
off a rendered frame to check the numbers.
