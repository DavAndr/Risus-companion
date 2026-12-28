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

fn request_android_export(
    suggested_name: &str,
    contents: Vec<u8>,
    share: bool,
    request: impl FnOnce(&[u8], &str, bool) -> Result<(), String>,
) -> Result<(), PlatformError> {
    request(&contents, suggested_name, share).map_err(PlatformError::Failure)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_export_request_receives_contents() {
        let mut captured = None;
        let result = request_android_export(
            "Ficha.json",
            vec![1, 2, 3],
            false,
            |contents, filename, share| {
                captured = Some((contents.to_vec(), filename.to_string(), share));
                Ok(())
            },
        );

        assert_eq!(result, Ok(()));
        assert_eq!(
            captured,
            Some((vec![1, 2, 3], "Ficha.json".to_string(), false))
        );
    }
}
