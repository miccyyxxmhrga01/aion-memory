# Run with the x64 MSVC Rust toolchain and WiX 3.14.1 binaries.
param([string]$WixBin = "$PSScriptRoot\..\target\wix314")
$ErrorActionPreference = 'Stop'
$WixBin = (Resolve-Path $WixBin).Path
Push-Location $PSScriptRoot
try {
    if (!(rustc -vV | Select-String '^host: x86_64-pc-windows-msvc$')) {
        throw 'Use the Windows x64 MSVC toolchain.'
    }
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    $version = ($metadata.packages | Where-Object name -eq 'aion-native').version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected a numeric MSI version.' }
    cargo build --release --locked -p aion-native --target-dir ..\target
    if ($LASTEXITCODE) { throw 'Cargo build failed.' }
    $out = '..\target\installer'
    New-Item -ItemType Directory -Force $out | Out-Null
    rustc --edition 2021 -O generate-icon.rs -o "$out\generate-icon.exe"
    if ($LASTEXITCODE) { throw 'Native icon generator compilation failed.' }
    & "$out\generate-icon.exe" "$out\AionNative.ico"
    if ($LASTEXITCODE) { throw 'Native icon generation failed.' }
    $license = (Get-Content ..\..\LICENSE) -join '\par '
    Set-Content "$out\License.rtf" "{\rtf1\ansi\fs18 $license}" -Encoding ASCII
    $name = "Aion-Native-$version-x64.msi"
    & "$WixBin\candle.exe" -arch x64 "-dVersion=$version" -out "$out\Aion.wixobj" Aion.wxs
    if ($LASTEXITCODE) { throw 'WiX compilation failed.' }
    & "$WixBin\light.exe" -ext WixUIExtension -out "$out\$name" "$out\Aion.wixobj"
    if ($LASTEXITCODE) { throw 'WiX linking failed.' }
    $hash = (Get-FileHash "$out\$name" -Algorithm SHA256).Hash.ToLowerInvariant()
    Set-Content "$out\$name.sha256" "$hash  $name" -Encoding ASCII
    Get-Item "$out\$name", "$out\$name.sha256"
} finally {
    Pop-Location
}
