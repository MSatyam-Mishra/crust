//! Pickers in a browser.
//!
//! The web has its own way of choosing files — an `<input type="file">` the
//! page owns — and Crust does not reach into the page yet, so asking for one
//! says so rather than doing nothing.

use super::{PickRequest, PlatformException, XFile};

pub(crate) async fn pick(_request: PickRequest) -> Result<Vec<XFile>, PlatformException> {
    Err(PlatformException::new(
        "unsupported",
        "picking files is not supported in a browser yet",
    ))
}
