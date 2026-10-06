//! [`CachedPaint`]: draw a subtree once, then blit it.
//!
//! A background is painted on every frame like everything else, and a
//! full-screen one made of thousands of shapes is not cheap: a radial pool of
//! light on this renderer measured 4.5 ms a frame on a desktop, which is a
//! quarter of a frame's budget spent on something that never changes.
//!
//! This paints its child into an offscreen bitmap and then draws that bitmap
//! instead, repainting only when the box it was given changes size. Flutter
//! calls the idea a repaint boundary.
//!
//! ```no_run
//! use crust::widgets::*;
//!
//! # fn demo(backdrop: Widget, page: Widget) -> Widget {
//! Stack::new(children![
//!     // Expensive, and the same every frame — so paint it once.
//!     Positioned::fill(CachedPaint::new(backdrop)),
//!     page,
//! ])
//! .into_widget()
//! # }
//! ```
//!
//! **Use it for what does not change.** The cache is thrown away and redrawn
//! when the size changes, and nothing else invalidates it — so a child that
//! animates, or that reads state which later differs, will keep showing the
//! frame it was first painted in. For those, paint normally.

use std::cell::RefCell;
use std::rc::Rc;

use crate::canvas::{Canvas, ImageData};
use crate::framework::{BuildContext, IntoWidget, RenderObjectWidget, Widget};
use crate::geometry::{BoxConstraints, Offset, Rect, Size};
use crate::render::{HitTestResult, RenderObject};

/// Paints its child once and reuses the result. See the
/// [module documentation](self).
pub struct CachedPaint {
    child: Widget,
}

impl CachedPaint {
    pub fn new<M>(child: impl IntoWidget<M>) -> CachedPaint {
        CachedPaint { child: child.into_widget() }
    }
}

impl RenderObjectWidget for CachedPaint {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderCached {
            child: cx.build_child(0, &self.child),
            size: Size::ZERO,
            cache: RefCell::new(None),
        })
    }
}

struct RenderCached {
    child: Box<dyn RenderObject>,
    size: Size,
    /// The bitmap and the physical size it was painted for. Kept behind a
    /// `RefCell` because painting takes `&self` — the cache is an
    /// implementation detail of drawing, not a change to the tree.
    cache: RefCell<Option<(Rc<ImageData>, u32, u32)>>,
}

impl RenderObject for RenderCached {
    fn layout(&mut self, constraints: BoxConstraints) -> Size {
        let size = self.child.layout(constraints);
        if size != self.size {
            // A new size means the old bitmap is the wrong shape.
            *self.cache.borrow_mut() = None;
            self.size = size;
        }
        size
    }

    fn size(&self) -> Size {
        self.size
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        let scale = canvas.scale();
        let width = (self.size.width * scale).ceil().max(1.0) as u32;
        let height = (self.size.height * scale).ceil().max(1.0) as u32;
        if width == 0 || height == 0 {
            return;
        }

        let needs_paint = match &*self.cache.borrow() {
            Some((_, w, h)) => *w != width || *h != height,
            None => true,
        };
        if needs_paint {
            // Painted at the origin of its own bitmap, so the cache does not
            // depend on where the widget happens to sit.
            let mut offscreen = Canvas::new(width, height, scale);
            self.child.paint(&mut offscreen, Offset::ZERO);
            *self.cache.borrow_mut() = Some((Rc::new(offscreen.into_image()), width, height));
        }

        if let Some((image, _, _)) = &*self.cache.borrow() {
            canvas.draw_image(image, Rect::from_ltwh(offset.dx, offset.dy, self.size.width, self.size.height));
        }
    }

    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        self.child.hit_test(position, result)
    }
}
