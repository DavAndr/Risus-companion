use std::{
    mem::ManuallyDrop,
    sync::{Mutex, OnceLock},
};

use jni::{
    JNIEnv, JavaVM,
    objects::{JByteArray, JClass, JObject, JString, JValue},
    sys::jint,
};
use slint::android::AndroidApp;

const MAX_IMPORT_SIZE: usize = 5 * 1024 * 1024;

static ANDROID_APP: OnceLock<Mutex<Option<AndroidApp>>> = OnceLock::new();
static EVENTS: OnceLock<Mutex<Vec<BridgeEvent>>> = OnceLock::new();

#[derive(Debug)]
pub enum BridgeEvent {
    Imported(Result<Vec<u8>, String>),
    ImportCancelled,
    Exported(Result<(), String>),
    ExportCancelled,
    Failure(String),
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

pub fn request_export(path: &str, filename: &str, share: bool) -> Result<(), String> {
    with_activity(|env, activity| {
        let path = env.new_string(path).map_err(|error| error.to_string())?;
        let filename = env
            .new_string(filename)
            .map_err(|error| error.to_string())?;
        env.call_method(
            activity,
            "requestExport",
            "(Ljava/lang/String;Ljava/lang/String;Z)V",
            &[
                JValue::Object(&path),
                JValue::Object(&filename),
                JValue::Bool(u8::from(share)),
            ],
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
    })
}

pub fn take_events() -> Vec<BridgeEvent> {
    let Some(events) = EVENTS.get() else {
        return Vec::new();
    };
    let mut queue = match events.lock() {
        Ok(queue) => queue,
        Err(poisoned) => {
            let mut queue = poisoned.into_inner();
            queue.push(BridgeEvent::Failure(
                "Se recuperó la cola de eventos del puente Android.".to_string(),
            ));
            events.clear_poison();
            queue
        }
    };
    std::mem::take(&mut *queue)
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
    let events = EVENTS.get_or_init(|| Mutex::new(Vec::new()));
    match events.lock() {
        Ok(mut queue) => queue.push(event),
        Err(poisoned) => {
            let mut queue = poisoned.into_inner();
            queue.push(BridgeEvent::Failure(
                "Se recuperó la cola de eventos del puente Android.".to_string(),
            ));
            queue.push(event);
            events.clear_poison();
        }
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
        if length > MAX_IMPORT_SIZE {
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
