//! Desktop pickers: the OS file dialogs (rfd).

use super::{PickKind, PickRequest, PlatformException, XFile};

pub(crate) async fn pick(request: PickRequest) -> Result<Vec<XFile>, PlatformException> {
    let mut dialog = rfd::AsyncFileDialog::new();
    if let Some(title) = &request.title {
        dialog = dialog.set_title(title);
    }
    if !request.extensions.is_empty() {
        dialog = dialog.add_filter(request.type_label, &request.extensions);
    }
    match request.kind {
        PickKind::Files if request.multiple => Ok(dialog
            .pick_files()
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|f| XFile::new(f.path().to_string_lossy().into_owned()))
            .collect()),
        PickKind::Files => Ok(dialog
            .pick_file()
            .await
            .map(|f| XFile::new(f.path().to_string_lossy().into_owned()))
            .into_iter()
            .collect()),
        PickKind::Directory => Ok(dialog
            .pick_folder()
            .await
            .map(|f| XFile::new(f.path().to_string_lossy().into_owned()))
            .into_iter()
            .collect()),
        PickKind::Save { file_name, bytes } => {
            let Some(handle) = dialog.set_file_name(file_name).save_file().await else { return Ok(Vec::new()) };
            let path = handle.path().to_path_buf();
            if let Some(bytes) = bytes {
                std::fs::write(&path, bytes)
                    .map_err(|e| PlatformException::new("write_failed", format!("{}: {e}", path.display())))?;
            }
            Ok(vec![XFile::new(path.to_string_lossy().into_owned())])
        }
        // Desktops have no camera picker; Flutter's image_picker behaves the same
        // way unless a camera delegate is registered.
        PickKind::Capture { .. } => Err(PlatformException::new(
            "camera_delegate_not_set",
            "The camera is only available on Android; pick from files instead on desktop.",
        )),
    }
}
