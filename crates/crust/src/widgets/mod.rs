//! The widgets library — the equivalent of `package:flutter/widgets.dart`.
//!
//! `use crust::widgets::*;` gives you the core framework without Material Design.

mod animated;
mod async_builder;
mod cached;
mod basic;
mod editable_text;
mod image;
mod gesture;
mod icon;
mod layout;
mod list;
mod overlay;
mod scroll;
mod scroll_controller;
mod table;
mod viewport;

pub use self::animated::{
    AlignTransition, AnimatedAlign, AnimatedBuilder, AnimatedContainer, AnimatedOpacity, AnimatedPadding,
    AnimatedSwitcher, FadeTransition, FractionalTranslation, RotationTransition, ScaleTransition, SizeTransition,
    SlideTransition, Transform, TweenAnimationBuilder,
};
pub use self::async_builder::{FutureBuilder, IntoTask};
pub use self::basic::{
    Align, Builder, Center, ClipRRect, ClipRect, ColoredBox, ConstrainedBox, Container, CustomPaint, DecoratedBox,
    DecorationPosition, DefaultTextStyle, IgnorePointer, Opacity, Padding, Provider, SafeArea, SizedBox, Text,
};
pub use self::image::{
    AssetImage, BoxFit, FileImage, Image, ImageCache, ImageChunkEvent, ImageProvider, ImageStatus, MemoryImage,
    NetworkImage, RawImage,
};
pub use self::cached::CachedPaint;
pub use self::editable_text::{EditableText, SelectableText, TextEditingController, TextRange, TextSelection};
pub use self::gesture::{GestureDetector, HitTestBehavior, MouseRegion};
pub use self::icon::{Grid, Icon, IconData, IconTheme, IconThemeData, Icons};
pub use self::layout::{
    Column, CrossAxisAlignment, Expanded, Flex, Flexible, IndexedStack, MainAxisAlignment, MainAxisSize, Positioned,
    Row, Spacer, Stack, StackFit, Wrap, WrapCrossAlignment,
};
pub use self::list::{ListView, ListViewState};
pub use self::overlay::{Overlay, OverlayEntry, OverlayHost, OverlayId, OverlayState};
pub use self::table::{
    FixedColumnWidth, FlexColumnWidth, FractionColumnWidth, IntrinsicColumnWidth, IntoTableRows, Table, TableBorder,
    TableCell, TableCellVerticalAlignment, TableColumnWidth, TableRow,
};
pub use self::scroll::{ScrollState, SingleChildScrollView};
pub use self::scroll_controller::ScrollController;

pub use crate::app::{run_app, run_app_with};
pub use crate::window::{WindowChannel, WindowController, WindowId, WindowOptions};
pub use crate::http::{
    json, BaseOptions, CancelToken, Http, HttpException, HttpExceptionType, FormData, Headers, IntoPairs, Json,
    MultipartFile, Options, RequestOptions, Response, ResponseType,
};
pub use crate::paths;
pub use crate::picker::{
    CameraDevice, FilePicker, FilePickerResult, FileType, ImagePicker, ImageSource, PlatformException, PlatformFile,
    XFile,
};
pub use crate::runtime::{
    block_on, compute, delayed, spawn, AsyncError, AsyncSnapshot, ConnectionState, DynError, Task,
};
pub use crate::animation::{
    Animation, AnimationController, AnimationStatus, ColorTween, Curve, CurvedAnimation, Curves, Lerp, Tween,
};
pub use crate::assets::RootBundle;
/// The clock that also works in a browser; see [`crust::time`](crate::time).
pub use crate::time::Instant;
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
pub use crate::semantics::{Semantics, SemanticsProperties, SemanticsRole};
pub use crate::text::{
    register_font, FontFamily, FontLoader, FontStyle, FontWeight, TextAlign, TextDecoration, TextOverflow, TextStyle,
};
