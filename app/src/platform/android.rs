#![allow(dead_code)]
use super::{FilePicker, PickedFile, PlatformError};

pub(crate) struct AndroidFilePicker;

impl FilePicker for AndroidFilePicker {
    fn pick_import(&self, on_done: Box<dyn FnOnce(Result<PickedFile, PlatformError>)>) {
        match crate::android_bridge::request_import() {
            Ok(()) => {
                let _ = on_done;
            }
            Err(error) => on_done(Err(PlatformError::Failure(error))),
        }
    }

    fn save_export(
        &self,
        suggested_name: &str,
        contents: Vec<u8>,
        on_done: Box<dyn FnOnce(Result<(), PlatformError>)>,
    ) {
        match super::request_android_export(
            suggested_name,
            contents,
            false,
            crate::android_bridge::request_export,
        ) {
            Ok(()) => {
                let _ = on_done;
            }
            Err(error) => on_done(Err(error)),
        }
    }

    fn share(
        &self,
        suggested_name: &str,
        contents: Vec<u8>,
        on_done: Box<dyn FnOnce(Result<(), PlatformError>)>,
    ) {
        match super::request_android_export(
            suggested_name,
            contents,
            true,
            crate::android_bridge::request_export,
        ) {
            Ok(()) => {
                let _ = on_done;
            }
            Err(error) => on_done(Err(error)),
        }
    }
}
