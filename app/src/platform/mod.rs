#![allow(dead_code)]
use std::rc::Rc;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum PlatformError {
    Cancelled,
    Failure(String),
}

#[derive(Clone, Debug)]
pub(crate) struct PickedFile {
    pub(crate) name: String,
    pub(crate) contents: Vec<u8>,
}

pub(crate) trait FilePicker {
    fn pick_import(&self, on_done: Box<dyn FnOnce(Result<PickedFile, PlatformError>)>);
    fn save_export(
        &self,
        suggested_name: &str,
        contents: Vec<u8>,
        on_done: Box<dyn FnOnce(Result<(), PlatformError>)>,
    );
    fn share(
        &self,
        suggested_name: &str,
        contents: Vec<u8>,
        on_done: Box<dyn FnOnce(Result<(), PlatformError>)>,
    );
}

#[cfg(target_os = "android")]
mod android;
#[cfg(not(target_os = "android"))]
mod desktop;

#[cfg(target_os = "android")]
pub(crate) use android::AndroidFilePicker;
#[cfg(not(target_os = "android"))]
pub(crate) use desktop::DesktopFilePicker;

pub(crate) fn create_file_picker() -> Rc<dyn FilePicker> {
    #[cfg(not(target_os = "android"))]
    {
        Rc::new(DesktopFilePicker)
    }
    #[cfg(target_os = "android")]
    {
        Rc::new(AndroidFilePicker)
    }
}
