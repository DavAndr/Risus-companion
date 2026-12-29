param(
    [ValidateSet("aarch64-linux-android", "x86_64-linux-android", "universal")]
    [string]$Target = "aarch64-linux-android",
    [switch]$Release,
    [switch]$Install
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$targets = switch ($Target) {
    "universal" { @("aarch64-linux-android", "x86_64-linux-android") }
    default { @($Target) }
}
$abis = @{
    "aarch64-linux-android" = "arm64-v8a"
    "x86_64-linux-android" = "x86_64"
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

$cargoProfile = if ($Release) { "release" } else { "debug" }
$releaseSigning = $null
if ($Release) {
    $propertiesPath = Join-Path $root "keystore.properties"
    if (-not (Test-Path -LiteralPath $propertiesPath)) {
        throw "No se encontró keystore.properties para firmar el release."
    }

    $releaseSigning = @{}
    foreach ($line in Get-Content -LiteralPath $propertiesPath) {
        $trimmedLine = $line.Trim()
        if ($trimmedLine.Length -eq 0 -or $trimmedLine.StartsWith("#") -or
            $trimmedLine.StartsWith("!")) {
            continue
        }
        if ($trimmedLine -notmatch '^([^=:]+?)\s*[=:]\s*(.*)$') {
            throw "Línea inválida en keystore.properties."
        }

        $propertyName = $Matches[1].Trim()
        $propertyValue = $Matches[2].Trim()
        if ($propertyValue.Length -ge 2 -and
            (($propertyValue.StartsWith('"') -and $propertyValue.EndsWith('"')) -or
             ($propertyValue.StartsWith("'") -and $propertyValue.EndsWith("'")))) {
            $propertyValue = $propertyValue.Substring(1, $propertyValue.Length - 2)
        }
        $releaseSigning[$propertyName] = $propertyValue
    }
    foreach ($requiredProperty in @("storeFile", "storePassword", "keyPassword")) {
        if ([string]::IsNullOrWhiteSpace($releaseSigning[$requiredProperty])) {
            throw "Falta la propiedad $requiredProperty en keystore.properties."
        }
    }
    if ($releaseSigning["keyAlias"] -ne "release") {
        throw "El alias configurado en keystore.properties debe ser release."
    }
    $keystorePath = $releaseSigning["storeFile"]
    $keystore = if ([System.IO.Path]::IsPathRooted($keystorePath)) {
        $keystorePath
    } else {
        Join-Path $root $keystorePath
    }
    if (-not (Test-Path -LiteralPath $keystore)) {
        throw "No se encontró el keystore: $keystore"
    }
}

Push-Location $root
$temp = Join-Path $env:TEMP ("risus-android-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $temp | Out-Null
$previousCargoApkKeystore = [Environment]::GetEnvironmentVariable(
    "CARGO_APK_RELEASE_KEYSTORE",
    [EnvironmentVariableTarget]::Process
)
$previousCargoApkPassword = [Environment]::GetEnvironmentVariable(
    "CARGO_APK_RELEASE_KEYSTORE_PASSWORD",
    [EnvironmentVariableTarget]::Process
)
try {
    if ($Release) {
        $env:CARGO_APK_RELEASE_KEYSTORE = $keystore
        $env:CARGO_APK_RELEASE_KEYSTORE_PASSWORD = $releaseSigning["storePassword"]
    }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $apks = @{}
    foreach ($buildTarget in $targets) {
        $cargoArgs = @(
            "apk", "build", "--manifest-path", $manifest, "--package",
            "risus-companion-app", "--lib", "--target", $buildTarget
        )
        if ($Release) {
            $cargoArgs += "--release"
        }
        & cargo @cargoArgs
        if ($LASTEXITCODE -ne 0) {
            throw "Falló cargo apk build para $buildTarget."
        }

        $abi = $abis[$buildTarget]
        $nativeLibraryEntry = "lib/$abi/librisus_companion_app.so"
        $apk = $null
        foreach ($candidate in @(
            (Join-Path $root "target\$cargoProfile\apk\risus-companion.apk"),
            (Join-Path $root "target\$buildTarget\$cargoProfile\apk\risus-companion.apk")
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

        $stagedApk = Join-Path $temp "$buildTarget.apk"
        Copy-Item -LiteralPath $apk.FullName -Destination $stagedApk
        $apks[$buildTarget] = $stagedApk
    }

    $baseTarget = if ($Target -eq "x86_64-linux-android") {
        "x86_64-linux-android"
    } else {
        "aarch64-linux-android"
    }
    $baseApk = $apks[$baseTarget]

    $classes = Join-Path $temp "classes"
    $dexOut = Join-Path $temp "dex"
    New-Item -ItemType Directory -Path $classes, $dexOut -Force | Out-Null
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
    $sourceZip = [System.IO.Compression.ZipFile]::OpenRead($baseApk)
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

            if ($Target -eq "universal") {
                $x86Zip = [System.IO.Compression.ZipFile]::OpenRead($apks["x86_64-linux-android"])
                try {
                    $x86Libraries = @($x86Zip.Entries | Where-Object {
                        $_.FullName -like "lib/x86_64/*" -and -not [string]::IsNullOrEmpty($_.Name)
                    })
                    if ($x86Libraries.Count -eq 0) {
                        throw "El APK x86_64 no contiene bibliotecas nativas."
                    }
                    foreach ($entry in $x86Libraries) {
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
                } finally {
                    $x86Zip.Dispose()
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

    if (-not $Release) {
        $keystore = Join-Path $env:USERPROFILE ".android\debug.keystore"
        if (-not (Test-Path -LiteralPath $keystore)) {
            throw "No se encontró el keystore: $keystore"
        }
    }
    $outputDir = Join-Path $root "target\android"
    New-Item -ItemType Directory -Path $outputDir -Force | Out-Null
    $apkName = switch ($Target) {
        "aarch64-linux-android" { "risus-companion.apk" }
        "x86_64-linux-android" { "risus-companion-x86_64.apk" }
        "universal" { "risus-companion-universal.apk" }
    }
    if ($Release) {
        $apkName = $apkName -replace "\.apk$", "-release.apk"
    }
    $finalApk = Join-Path $outputDir $apkName
    if ($Release) {
        $env:RISUS_ANDROID_STORE_PASSWORD = $releaseSigning["storePassword"]
        $env:RISUS_ANDROID_KEY_PASSWORD = $releaseSigning["keyPassword"]
        try {
            & $apksigner sign --ks $keystore --ks-type PKCS12 --ks-key-alias release `
                --ks-pass env:RISUS_ANDROID_STORE_PASSWORD `
                --key-pass env:RISUS_ANDROID_KEY_PASSWORD `
                --out $finalApk $aligned
        } finally {
            Remove-Item Env:\RISUS_ANDROID_STORE_PASSWORD -ErrorAction SilentlyContinue
            Remove-Item Env:\RISUS_ANDROID_KEY_PASSWORD -ErrorAction SilentlyContinue
        }
    } else {
        & $apksigner sign --ks $keystore --ks-key-alias androiddebugkey `
            --ks-pass pass:android --key-pass pass:android --out $finalApk $aligned
    }
    if ($LASTEXITCODE -ne 0) {
        throw "No se pudo firmar el APK integrado."
    }
    & $apksigner verify $finalApk
    if ($LASTEXITCODE -ne 0) {
        throw "La verificación de firma del APK falló."
    }
} finally {
    Remove-Item -LiteralPath $temp -Recurse -Force
    Pop-Location
    if ($null -eq $previousCargoApkKeystore) {
        Remove-Item Env:\CARGO_APK_RELEASE_KEYSTORE -ErrorAction SilentlyContinue
    } else {
        $env:CARGO_APK_RELEASE_KEYSTORE = $previousCargoApkKeystore
    }
    if ($null -eq $previousCargoApkPassword) {
        Remove-Item Env:\CARGO_APK_RELEASE_KEYSTORE_PASSWORD -ErrorAction SilentlyContinue
    } else {
        $env:CARGO_APK_RELEASE_KEYSTORE_PASSWORD = $previousCargoApkPassword
    }
}

if ($Install) {
    & adb install -r $finalApk
    if ($LASTEXITCODE -ne 0) {
        throw "No se pudo instalar el APK en el dispositivo."
    }
}
