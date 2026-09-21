//! Constant aliases for enum values, so the Flutter DSL can map `Enum.value`
//! uniformly to `Enum::VALUE` (e.g. `MainAxisAlignment.center` →
//! `MainAxisAlignment::CENTER`). They are equally usable from plain Rust.

use crate::decoration::BoxShape;
use crate::geometry::Axis;
use crate::input::MouseCursor;
use crate::material::Brightness;
use crate::render::FlexFit;
use crate::text::TextAlign;
use crate::widgets::{
    BoxFit, CrossAxisAlignment, DecorationPosition, HitTestBehavior, MainAxisAlignment, MainAxisSize, StackFit,
};

macro_rules! enum_consts {
    ($($ty:ident { $($name:ident = $variant:ident),* $(,)? })*) => {
        $(impl $ty { $(pub const $name: $ty = $ty::$variant;)* })*
    };
}

enum_consts! {
    MainAxisAlignment {
        START = Start, END = End, CENTER = Center,
        SPACE_BETWEEN = SpaceBetween, SPACE_AROUND = SpaceAround, SPACE_EVENLY = SpaceEvenly,
    }
    CrossAxisAlignment { START = Start, END = End, CENTER = Center, STRETCH = Stretch }
    MainAxisSize { MIN = Min, MAX = Max }
    TextAlign { START = Start, LEFT = Left, CENTER = Center, RIGHT = Right, END = End, LEADING = Start, TRAILING = End }
    StackFit { LOOSE = Loose, EXPAND = Expand, PASSTHROUGH = Passthrough }
    Axis { HORIZONTAL = Horizontal, VERTICAL = Vertical }
    BoxFit {
        FILL = Fill, CONTAIN = Contain, COVER = Cover,
        FIT_WIDTH = FitWidth, FIT_HEIGHT = FitHeight, NONE = None, SCALE_DOWN = ScaleDown,
    }
    FlexFit { TIGHT = Tight, LOOSE = Loose }
    HitTestBehavior { DEFER_TO_CHILD = DeferToChild, OPAQUE = Opaque, TRANSLUCENT = Translucent }
    MouseCursor { DEFER = Defer, BASIC = Basic, CLICK = Click, TEXT = Text, FORBIDDEN = Forbidden, GRAB = Grab }
    Brightness { LIGHT = Light, DARK = Dark }
    BoxShape { RECTANGLE = Rectangle, CIRCLE = Circle }
    DecorationPosition { BACKGROUND = Background, FOREGROUND = Foreground }
}
