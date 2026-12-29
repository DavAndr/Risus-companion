# Risus Companion

Aplicación móvil para crear y consultar fichas de personajes de Risus: The Anything RPG. Se ejecuta en escritorio y Android.

## Requisitos

- Rust estable, instalado con `rustup`.
- Para Android: Android SDK, Android NDK side-by-side, Java y `cargo-apk`.
- `minSdk` 24 (Android 7.0); el APK apunta a Android 17 (`targetSdk` 37) y
  debería ser instalable en Android 7.0 y versiones posteriores.

Instalá el empaquetador Android y agregá los targets ARM64 y x86_64 (este último sirve para emuladores x86_64):

```powershell
cargo install cargo-apk --version 0.10.0
rustup target add aarch64-linux-android x86_64-linux-android
```

Configurá `ANDROID_HOME` para que apunte al SDK, `ANDROID_NDK_ROOT` a la versión instalada del NDK y `JAVA_HOME` a un JDK. Instalá Android SDK Platform 37 y Android NDK (Side by side) desde Android Studio > SDK Manager.

Si Android Studio instala la plataforma como `android-37.0`, `cargo-apk 0.10.0` no reconoce ese nombre. En PowerShell, creá un alias una sola vez:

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

La app usa una actividad Java pequeña para recibir los resultados del selector SAF y abrir Android Sharesheet; el dominio y la interfaz siguen en Rust y Slint. El script compila esa actividad, la integra al APK y vuelve a firmarlo.
Con `ANDROID_HOME`, `ANDROID_NDK_ROOT` y `JAVA_HOME` configurados, ejecutá:

```powershell
$env:ANDROID_NDK_ROOT = Get-ChildItem "$env:ANDROID_HOME\ndk" -Directory |
    Sort-Object { [version]$_.Name } -Descending |
    Select-Object -First 1 -ExpandProperty FullName
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\Build-Android.ps1
```

El APK firmado queda en `target\android\risus-companion.apk`. Para instalarlo en un dispositivo conectado con depuración USB autorizada, usá:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\Build-Android.ps1 -Install
```

El comando anterior genera la variante ARM64 para teléfonos y tablets ARM64. Para un emulador cuya ABI sea `x86_64`, generá e instalá la variante nativa:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\Build-Android.ps1 -Target x86_64-linux-android -Install
```

Ese APK queda en `target\android\risus-companion-x86_64.apk`. No uses el APK ARM64 en un emulador x86_64: dependería de la capa de traducción ARM del emulador.

Para crear un único APK universal con ambas arquitecturas (más grande, pero Android selecciona automáticamente la biblioteca adecuada), ejecutá:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\Build-Android.ps1 -Target universal
```

El archivo queda en `target\android\risus-companion-universal.apk` y sirve tanto para dispositivos ARM64 como para emuladores x86_64.

Para compilar el APK universal optimizado y firmarlo con la clave de release, configurá `keystore.properties` en la raíz del proyecto con `storeFile`, `storePassword`, `keyAlias=release` y `keyPassword`. Por ejemplo, `storeFile` puede ser una ruta Windows entre comillas:

```properties
storeFile="C:\Users\TU_USUARIO\Desktop\release key\my-release-key.jks"
storePassword=CONTRASEÑA_DEL_KEYSTORE
keyAlias=release
keyPassword=CONTRASEÑA_DE_LA_CLAVE
```

Desde la raíz del proyecto, ejecutá:

```powershell
$env:ANDROID_NDK_ROOT = Get-ChildItem "$env:ANDROID_HOME\ndk" -Directory |
    Sort-Object { [version]$_.Name } -Descending |
    Select-Object -First 1 -ExpandProperty FullName
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\Build-Android.ps1 -Target universal -Release
```

El script compila ARM64 y x86_64, integra ambas arquitecturas y firma el APK con el alias `release` y un keystore PKCS12. No hace falta ejecutar `apksigner` aparte. El archivo firmado queda en `target\android\risus-companion-universal-release.apk`. Mantené `keystore.properties` privado; no lo compartas ni lo agregues al repositorio.

El backend Android de Slint usa `android-activity`; la entrada nativa es `android_main`. Para el detalle del backend y las variables de entorno, consultá la [documentación de Slint para Android](https://docs.slint.dev/latest/docs/rust/slint/android/).

### Diagnóstico de problemas al iniciar en Android

El APK incluye código Java para su actividad; el manifiesto debe declarar `hasCode=true`. Si la aplicación todavía no abre, conectá el dispositivo con depuración USB autorizada y, desde PowerShell, ejecutá:

```powershell
adb logcat -c
adb shell monkey -p com.davandr.risuscompanion 1
Start-Sleep -Seconds 5
adb logcat -d -v threadtime |
    Select-String -Pattern "risuscompanion|AndroidRuntime|FATAL EXCEPTION|ActivityTaskManager|NativeActivity|libc|DEBUG" |
    Set-Content .\android-startup.log
adb shell getprop ro.build.version.release
adb shell getprop ro.build.version.sdk
```

Compartí `android-startup.log` y la versión de Android junto con el modelo del dispositivo. Revisá el archivo antes de enviarlo y quitá cualquier dato personal que no quieras compartir.

Si el registro indica `ABI: 'x86_64'`, usá la variante x86_64 o el APK universal; el APK ARM64 está destinado a dispositivos ARM64.

## Avances y archivos JSON

Desde la ficha se puede registrar un avance de fin de aventura, un salto a mitad de partida, la variante long-haul (un solo cliché) o asignar el dado ganado a un cliché nuevo. Se tira un d6 por cada dado permanente del cliché desafiado; el avance se aplica solo si todos los resultados son pares. El historial exitoso se guarda en la ficha.

La lista permite importar JSON y la vista de ficha permite solicitar su exportación o compartición. En Android se usa el selector nativo SAF; al compartir, primero se elige dónde guardar el JSON y luego se abre Android Sharesheet. En escritorio se usan diálogos nativos de archivos. Si el UUID importado ya existe, se genera uno nuevo para evitar reemplazar una ficha local. Los supuestos de reglas se documentan en [docs/SUPUESTOS.md](docs/SUPUESTOS.md).

Actualmente la exportación Android tiene una limitación conocida: Rust entrega el nombre sugerido como ruta y Java intenta abrir esa ruta. Consultá el estado y la brecha en [docs/ARQUITECTURA.md](docs/ARQUITECTURA.md).

## Herramientas de juego

Desde la ficha de un personaje se accede al tirador de dados y a ajustes temporales de dados por cliché. La configuración permite cambiar el presupuesto inicial de fichas nuevas, los topes de creación, el modo GM y el tema. Las interpretaciones adoptadas para estas reglas están en [docs/SUPUESTOS.md](docs/SUPUESTOS.md).