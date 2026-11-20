param(
    [ValidateSet("aarch64-linux-android", "x86_64-linux-android")]
    [string]$Target = "aarch64-linux-android",
    [switch]$Install
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$target = $Target
$abi = switch ($target) {
    "aarch64-linux-android" { "arm64-v8a" }
    "x86_64-linux-android" { "x86_64" }
}
$manifest = Join-Path $root "app\Cargo.toml"
$source = Join-Path $root "app\android\src\com\davandr\risuscompanion\RisusActivity.java"
$androidHome = $env:ANDROID_HOME
if ([string]::IsNullOrWhiteSpace($androidHome)) {
    throw "Definí ANDROID_HOME antes de compilar Android."
}

$buildTools = Get-ChildItem (Join-Path $androidHome "build-tools") -Directory |
    Sort-Object { [version]$_.Name } -Descending |
    Select-Object -First 1
if ($null -eq $buildTools) {
    throw "No se encontró Android SDK Build Tools."
}
$platform = Get-ChildItem (Join-Path $androidHome "platforms") -Directory |
    Where-Object { $_.Name -match "^android-\d+$" } |
    Sort-Object { [int]($_.Name -replace "^android-", "") } -Descending |
    Select-Object -First 1
if ($null -eq $platform) {
    throw "No se encontró una plataforma Android SDK instalada."
}

$androidJar = Join-Path $platform.FullName "android.jar"
$javac = if ($env:JAVA_HOME) { Join-Path $env:JAVA_HOME "bin\javac.exe" } else { "javac" }
$d8 = Join-Path $buildTools.FullName "d8.bat"
$zipalign = Join-Path $buildTools.FullName "zipalign.exe"
$apksigner = Join-Path $buildTools.FullName "apksigner.bat"
if (-not (Test-Path $androidJar) -or -not (Test-Path $d8) -or
    -not (Test-Path $zipalign) -or -not (Test-Path $apksigner)) {
    throw "Faltan javac, d8, zipalign, apksigner o android.jar en las rutas de SDK/JDK."
}

Push-Location $root
try {
    & cargo apk build --manifest-path $manifest --package risus-companion-app --lib --target $target
    if ($LASTEXITCODE -ne 0) {
        throw "Falló cargo apk build."
    }

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $nativeLibraryEntry = "lib/$abi/librisus_companion_app.so"
    $apk = $null
    foreach ($candidate in @(
        (Join-Path $root "target\debug\apk\risus-companion.apk"),
        (Join-Path $root "target\$target\debug\apk\risus-companion.apk")
    )) {
        if (-not (Test-Path $candidate)) {
            continue
        }
        $candidateZip = [System.IO.Compression.ZipFile]::OpenRead($candidate)
        try {
            if ($null -ne $candidateZip.GetEntry($nativeLibraryEntry)) {
                $apk = Get-Item -LiteralPath $candidate
                break
            }
        } finally {
            $candidateZip.Dispose()
        }
    }
    if ($null -eq $apk) {
        throw "cargo-apk no generó un APK con la biblioteca esperada: $nativeLibraryEntry."
    }

    $temp = Join-Path $env:TEMP ("risus-android-" + [guid]::NewGuid().ToString("N"))
    $classes = Join-Path $temp "classes"
    $dexOut = Join-Path $temp "dex"
    New-Item -ItemType Directory -Path $classes, $dexOut -Force | Out-Null
    try {
        & $javac -source 8 -target 8 -classpath $androidJar -d $classes $source
        if ($LASTEXITCODE -ne 0) {
            throw "Falló la compilación del puente Android."
        }
        $classFiles = Get-ChildItem $classes -Filter "*.class" -File -Recurse |
            ForEach-Object { $_.FullName }
        & $d8 --lib $androidJar --min-api 24 --output $dexOut $classFiles
        if ($LASTEXITCODE -ne 0) {
            throw "Falló la generación de classes.dex."
        }

        $unsigned = Join-Path $temp "risus-companion-bridged.apk"
        $sourceZip = [System.IO.Compression.ZipFile]::OpenRead($apk.FullName)
        try {
            $destinationZip = [System.IO.Compression.ZipFile]::Open(
                $unsigned,
                [System.IO.Compression.ZipArchiveMode]::Create
            )
            try {
                foreach ($entry in $sourceZip.Entries) {
                    if ($entry.FullName -eq "classes.dex" -or $entry.FullName -match "^META-INF/.*\.(SF|RSA|DSA|EC)$") {
                        continue
                    }
                    $copy = $destinationZip.CreateEntry(
                        $entry.FullName,
                        [System.IO.Compression.CompressionLevel]::Optimal
                    )
                    $input = $entry.Open()
                    $output = $copy.Open()
                    try {
                        $input.CopyTo($output)
                    } finally {
                        $output.Dispose()
                        $input.Dispose()
                    }
                }
                [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
                    $destinationZip,
                    (Join-Path $dexOut "classes.dex"),
                    "classes.dex",
                    [System.IO.Compression.CompressionLevel]::Optimal
                ) | Out-Null
            } finally {
                $destinationZip.Dispose()
            }
        } finally {
            $sourceZip.Dispose()
        }

        $aligned = Join-Path $temp "risus-companion-aligned.apk"
        & $zipalign -f -p 4 $unsigned $aligned
        if ($LASTEXITCODE -ne 0) {
            throw "No se pudo alinear el APK integrado."
        }

        $keystore = Join-Path $env:USERPROFILE ".android\debug.keystore"
        if (-not (Test-Path $keystore)) {
            throw "No se encontró el keystore de desarrollo creado por cargo-apk: $keystore"
        }
        $outputDir = Join-Path $root "target\android"
        New-Item -ItemType Directory -Path $outputDir -Force | Out-Null
        $apkName = if ($target -eq "aarch64-linux-android") {
            "risus-companion.apk"
        } else {
            "risus-companion-x86_64.apk"
        }
        $finalApk = Join-Path $outputDir $apkName
        & $apksigner sign --ks $keystore --ks-key-alias androiddebugkey `
            --ks-pass pass:android --key-pass pass:android --out $finalApk $aligned
        if ($LASTEXITCODE -ne 0) {
            throw "No se pudo firmar el APK integrado."
        }
        & $apksigner verify $finalApk
        if ($LASTEXITCODE -ne 0) {
            throw "La verificación de firma del APK falló."
        }
    } finally {
        Remove-Item -LiteralPath $temp -Recurse -Force
    }
} finally {
    Pop-Location
}

if ($Install) {
    & adb install -r $finalApk
    if ($LASTEXITCODE -ne 0) {
        throw "No se pudo instalar el APK en el dispositivo."
    }
}
