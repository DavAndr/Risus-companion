use std::{
    cell::RefCell,
    collections::VecDeque,
    mem::ManuallyDrop,
    sync::{Mutex, OnceLock},
};

use jni::{
    JNIEnv, JavaVM,
    objects::{JByteArray, JClass, JObject, JString, JValue},
    sys::jint,
};
use risus_store::MAX_IMPORT_BYTES;
use slint::android::AndroidApp;

static ANDROID_APP: OnceLock<Mutex<Option<AndroidApp>>> = OnceLock::new();
static EVENT_BUFFER: OnceLock<Mutex<VecDeque<BridgeEvent>>> = OnceLock::new();

thread_local! {
    static EVENT_SINK: RefCell<Option<Box<dyn Fn(BridgeEvent)>>> = const { RefCell::new(None) };
}

#[derive(Clone, Debug)]
pub enum BridgeEvent {
    Imported(Result<Vec<u8>, String>),
    ImportCancelled,
    Exported(Result<(), String>),
    ExportCancelled,
}

pub fn initialize(app: AndroidApp) -> Result<(), String> {
    let app_slot = ANDROID_APP.get_or_init(|| Mutex::new(None));
    let mut current = app_slot
        .lock()
        .map_err(|_| "No se pudo inicializar la actividad Android.".to_string())?;
    *current = Some(app);
    Ok(())
}

pub fn request_import() -> Result<(), String> {
    with_activity(|env, activity| {
        env.call_method(activity, "requestImport", "()V", &[])
            .map(|_| ())
            .map_err(|error| error.to_string())
    })
}

pub fn request_export(contents: &[u8], filename: &str, share: bool) -> Result<(), String> {
    with_activity(|env, activity| {
        let contents = env
            .byte_array_from_slice(contents)
            .map_err(|error| error.to_string())?;
        let filename = env
            .new_string(filename)
            .map_err(|error| error.to_string())?;
        env.call_method(
            activity,
            "requestExport",
            "([BLjava/lang/String;Z)V",
            &[
                JValue::Object(&contents),
                JValue::Object(&filename),
                JValue::Bool(u8::from(share)),
            ],
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
    })
}

pub fn set_event_sink(handler: impl Fn(BridgeEvent) + 'static) {
    EVENT_SINK.with(|sink| {
        *sink.borrow_mut() = Some(Box::new(handler));
    });
    drain_event_buffer();
}

fn dispatch_event(event: BridgeEvent) {
    let delivered = EVENT_SINK.with(|sink| {
        if let Some(handler) = sink.borrow().as_ref() {
            handler(event.clone());
            true
        } else {
            false
        }
    });
    if !delivered {
        buffer_event(event);
    }
}

fn drain_event_buffer() {
    loop {
        let event = EVENT_BUFFER
            .get()
            .and_then(|buffer| buffer.lock().ok().and_then(|mut queue| queue.pop_front()));
        let Some(event) = event else {
            break;
        };
        dispatch_event(event);
    }
}

fn buffer_event(event: BridgeEvent) {
    let buffer = EVENT_BUFFER.get_or_init(|| Mutex::new(VecDeque::new()));
    match buffer.lock() {
        Ok(mut queue) => queue.push_back(event),
        Err(poisoned) => poisoned.into_inner().push_back(event),
    }
}

fn with_activity<T>(
    operation: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> Result<T, String>,
) -> Result<T, String> {
    let app_slot = ANDROID_APP
        .get()
        .ok_or_else(|| "El puente Android no está inicializado.".to_string())?;
    let app = app_slot
        .lock()
        .map_err(|_| "No se pudo acceder a la actividad Android.".to_string())?
        .clone()
        .ok_or_else(|| "La actividad Android no está disponible.".to_string())?;
    let vm =
        unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(|error| error.to_string())?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|error| error.to_string())?;
    // AndroidApp exposes an unowned global reference; JObject must not delete it.
    let activity = ManuallyDrop::new(unsafe { JObject::from_raw(app.activity_as_ptr().cast()) });
    operation(&mut env, &activity)
}

fn push_event(event: BridgeEvent) {
    if slint::invoke_from_event_loop({
        let event = event.clone();
        move || dispatch_event(event)
    })
    .is_err()
    {
        buffer_event(event);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_davandr_risuscompanion_RisusActivity_nativeOnImport(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    status: jint,
    data: JByteArray<'_>,
    detail: JString<'_>,
) {
    if status == 0 {
        push_event(BridgeEvent::ImportCancelled);
        return;
    }
    if status < 0 {
        push_event(BridgeEvent::Imported(Err(read_string(&mut env, &detail)
            .unwrap_or_else(|_| {
                "No se pudo importar el archivo.".to_string()
            }))));
        return;
    }

    let result = (|| {
        let length = env
            .get_array_length(&data)
            .map_err(|error| error.to_string())? as usize;
        if length > MAX_IMPORT_BYTES {
            return Err("El archivo supera el límite de importación de 5 MiB.".to_string());
        }
        env.convert_byte_array(&data)
            .map_err(|error| error.to_string())
    })();
    push_event(BridgeEvent::Imported(result));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_davandr_risuscompanion_RisusActivity_nativeOnExport(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    status: jint,
    detail: JString<'_>,
) {
    if status == 0 {
        push_event(BridgeEvent::ExportCancelled);
        return;
    }
    let result = if status > 0 {
        Ok(())
    } else {
        Err(read_string(&mut env, &detail)
            .unwrap_or_else(|_| "No se pudo completar la exportación.".to_string()))
    };
    push_event(BridgeEvent::Exported(result));
}

fn read_string(env: &mut JNIEnv<'_>, value: &JString<'_>) -> Result<String, String> {
    env.get_string(value)
        .map(|value| value.to_string_lossy().into_owned())
        .map_err(|error| error.to_string())
}
