# Risus Companion

Aplicación móvil para crear y consultar fichas de personajes de Risus: The
Anything RPG. La interfaz comienza en español rioplatense y se ejecuta en
escritorio y Android.

## Requisitos

- Rust estable, instalado con `rustup`.
- Para Android: Android SDK, Android NDK side-by-side, Java y `cargo-apk`.
- `minSdk` 24 (Android 7.0); el APK apunta a Android 17 (`targetSdk` 37) y
  debería ser instalable en Android 7.0 y versiones posteriores.

Instalá el empaquetador Android y agregá el target ARM64:

```powershell
cargo install cargo-apk --version 0.10.0
rustup target add aarch64-linux-android
```

Configurá `ANDROID_HOME` para que apunte al SDK, `ANDROID_NDK_ROOT` a la versión
instalada del NDK y `JAVA_HOME` a un JDK. Instalá Android SDK Platform 37 y
Android NDK (Side by side) desde Android Studio > SDK Manager.

Si Android Studio instala la plataforma como `android-37.0`, `cargo-apk 0.10.0`
no reconoce ese nombre. En PowerShell, creá un alias una sola vez:

```powershell
$platforms = Join-Path $env:ANDROID_HOME "platforms"
if ((Test-Path "$platforms\android-37.0") -and -not (Test-Path "$platforms\android-37")) {
    New-Item -ItemType Junction -Path "$platforms\android-37" -Target "$platforms\android-37.0"
}
```

## Ejecutar en escritorio

Desde la raíz del workspace:

```powershell
cargo run -p risus-companion-app
```

## Compilar e instalar en Android

Con un dispositivo conectado y la depuración USB autorizada, compilá, instalá
y ejecutá la aplicación con `cargo-apk`:

```powershell
$env:ANDROID_NDK_ROOT = Get-ChildItem "$env:ANDROID_HOME\ndk" -Directory |
    Sort-Object { [version]$_.Name } -Descending |
    Select-Object -First 1 -ExpandProperty FullName
cargo apk run --target aarch64-linux-android --lib -p risus-companion-app
```

Para generar el APK sin instalarlo:

```powershell
$env:ANDROID_NDK_ROOT = Get-ChildItem "$env:ANDROID_HOME\ndk" -Directory |
    Sort-Object { [version]$_.Name } -Descending |
    Select-Object -First 1 -ExpandProperty FullName
cargo apk build --target aarch64-linux-android --lib -p risus-companion-app
```

Instalá el APK generado manualmente en un dispositivo conectado:

```powershell
adb install -r "<ruta al APK generado por cargo-apk>"
```

El backend Android de Slint usa `android-activity`; la entrada nativa es
`android_main`. Para el detalle del backend y las variables de entorno, consultá
la [documentación de Slint para Android](https://docs.slint.dev/latest/docs/rust/slint/android/).

## Herramientas de juego

Desde la ficha de un personaje se accede al tirador de dados, a los contadores
temporales de combate y al uso de Lucky Shots. La configuración permite cambiar
el presupuesto inicial de fichas nuevas, los topes de creación, el modo GM y el
tema. Las interpretaciones adoptadas para estas reglas están en
[docs/REGLAS-FASE2.md](docs/REGLAS-FASE2.md).
