//! The widgets library — the equivalent of `package:flutter/widgets.dart`.
//!
//! `use crust::widgets::*;` gives you the core framework without Material Design.

mod animated;
mod basic;
mod editable_text;
mod gesture;
mod icon;
mod layout;
mod list;
mod scroll;
mod viewport;

pub use self::animated::{
    AlignTransition, AnimatedAlign, AnimatedBuilder, AnimatedContainer, AnimatedOpacity, AnimatedPadding,
    AnimatedSwitcher, FadeTransition, FractionalTranslation, RotationTransition, ScaleTransition, SizeTransition,
    SlideTransition, Transform, TweenAnimationBuilder,
};
pub use self::basic::{
    Align, BoxFit, Builder, Center, ClipRRect, ClipRect, IgnorePointer, ColoredBox, ConstrainedBox, Container, CustomPaint, DecoratedBox,
    DecorationPosition, DefaultTextStyle, Image, Opacity, Padding, Provider, SafeArea, SizedBox, Text,
};
pub use self::editable_text::{EditableText, TextEditingController, TextSelection};
pub use self::gesture::{GestureDetector, HitTestBehavior, MouseRegion};
pub use self::icon::{Grid, Icon, IconData, IconTheme, IconThemeData, Icons};
pub use self::layout::{
    Column, CrossAxisAlignment, Expanded, Flex, Flexible, IndexedStack, MainAxisAlignment, MainAxisSize, Positioned,
    Row, Spacer, Stack, StackFit,
};
pub use self::list::{ListView, ListViewState};
pub use self::scroll::{ScrollState, SingleChildScrollView};

pub use crate::app::{run_app, run_app_with, WindowOptions};
pub use crate::animation::{
    Animation, AnimationController, AnimationStatus, ColorTween, Curve, CurvedAnimation, Curves, Lerp, Tween,
};
pub use crate::assets::RootBundle;
pub use crate::services::Clipboard;
pub use crate::canvas::{Canvas, ImageData, Matrix, Path};
pub use crate::children;
pub use crust_macros::{flutter, swift};
pub use crate::color::{Color, Colors};
pub use crate::dsl::DartListExt;
pub use crate::decoration::{Border, BorderSide, BoxDecoration, BoxShadow, BoxShape};
pub use crate::framework::{
    mark_needs_build, BuildContext, ContextHandle, ElementId, ReadContext, IntoWidget, Key, MediaQuery, MediaQueryData, RenderObjectWidget, State,
    StateContext, StateHandle, StatefulWidget, StatelessWidget, ValueChanged, ValueKey, VoidCallback, Widget,
    WidgetBuilder,
};
pub use crate::geometry::{Alignment, Axis, BorderRadius, BoxConstraints, EdgeInsets, Offset, Rect, Size};
pub use crate::input::{KeyEvent, LogicalKey, MouseCursor, SystemMouseCursors};
pub use crate::render::{FlexFit, HitTestResult, RenderObject};
pub use crate::text::{
    register_font, FontFamily, FontLoader, FontStyle, FontWeight, TextAlign, TextDecoration, TextOverflow, TextStyle,
};
