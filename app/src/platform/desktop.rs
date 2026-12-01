#![allow(dead_code)]
use super::{FilePicker, PickedFile, PlatformError};

pub(crate) struct DesktopFilePicker;

impl FilePicker for DesktopFilePicker {
    fn pick_import(&self, on_done: Box<dyn FnOnce(Result<PickedFile, PlatformError>)>) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file()
        else {
            on_done(Err(PlatformError::Cancelled));
            return;
        };
        match std::fs::read(&path) {
            Ok(contents) => on_done(Ok(PickedFile {
                name: path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                contents,
            })),
            Err(error) => on_done(Err(PlatformError::Failure(error.to_string()))),
        }
    }

    fn save_export(
        &self,
        suggested_name: &str,
        contents: Vec<u8>,
        on_done: Box<dyn FnOnce(Result<(), PlatformError>)>,
    ) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .set_file_name(suggested_name)
            .save_file()
        else {
            on_done(Err(PlatformError::Cancelled));
            return;
        };
        on_done(match std::fs::write(path, contents) {
            Ok(()) => Ok(()),
            Err(error) => Err(PlatformError::Failure(error.to_string())),
        });
    }

    fn share(
        &self,
        suggested_name: &str,
        contents: Vec<u8>,
        on_done: Box<dyn FnOnce(Result<(), PlatformError>)>,
    ) {
        self.save_export(suggested_name, contents, on_done);
    }
}
