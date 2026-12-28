#Requires -Version 7.0
[CmdletBinding()]
param(
    [string] $OutputDirectory = 'dist/blood-rune',
    [string] $TargetDirectory = 'target/editions/Rune',
    [string] $ToolchainArchive,
    [switch] $MeasureKernels
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'
$manifest = Join-Path $root 'editions/rune/blood/Cargo.toml'
$output = [IO.Path]::GetFullPath($OutputDirectory)
$cache = [IO.Path]::GetFullPath($TargetDirectory)
if (Test-Path -LiteralPath $output) { throw "Choose a new output directory: $output" }
$work = Join-Path $cache ('blood-' + [guid]::NewGuid().ToString('N'))
$lib = Join-Path $work 'lib'
$stage = Join-Path $work 'portable'
$cpuBefore = $env:BLOOD_CPU
$libBefore = $env:RUSTIC_BLOOD_LIB
$pathBefore = $env:PATH
$storeBefore = $env:BLOOD_STD_STORE
try {
    [IO.Directory]::CreateDirectory($lib) | Out-Null
    [IO.Directory]::CreateDirectory($stage) | Out-Null
    # Match the Windows seed from Anomaly's .github/release/seed.json.
    $digest = '5a1b0c39c73243f5371d05e60f9f9880255f1d8e3b5069a86c4c77f4bf81b914'
    if (-not $ToolchainArchive) {
        $ToolchainArchive = Join-Path $work 'blood.zip'
        Invoke-WebRequest -Uri 'https://github.com/anomalyco/blood/releases/download/v0.0.25/blood-0.0.25-windows-x86_64.zip' -OutFile $ToolchainArchive
    }
    if ((Get-FileHash -LiteralPath $ToolchainArchive -Algorithm SHA256).Hash -ne $digest) {
        throw 'Blood 0.0.25 archive SHA-256 mismatch.'
    }
    $tools = Join-Path $work 'tools'
    Expand-Archive -LiteralPath $ToolchainArchive -DestinationPath $tools
    $blood = Join-Path $tools 'bin/blood.exe'
    $env:BLOOD_STD_STORE = Join-Path $tools 'share/blood/std-store'
    $env:BLOOD_CPU = 'x86-64'
    $env:RUSTIC_BLOOD_LIB = $lib
    $env:PATH = "$lib;$pathBefore"
    & $blood --version
    if ($LASTEXITCODE) { throw 'Blood compiler failed to start.' }
    # Isolate the package store from both the checkout and earlier builds.
    Copy-Item -Recurse -LiteralPath (Join-Path $root 'editions/rune/blood/native') -Destination (Join-Path $work 'native')
    Push-Location (Join-Path $work 'native')
    try {
        & $blood load .
        if ($LASTEXITCODE) { throw 'Blood package load failed.' }
        & $blood test --engine native --release
        if ($LASTEXITCODE) { throw 'Blood tests failed.' }
        & $blood build rustic_blood --release --lto off --emit cdylib --emit-header "$lib/rustic_blood.h" -o "$lib/rustic_blood.dll" --target windows-x64
        if ($LASTEXITCODE) { throw 'Blood DLL build failed.' }
    } finally { Pop-Location }

    Push-Location $root
    try {
        $buildArgs = @('--manifest-path', $manifest, '--locked', '--release', '--target', $target, '--target-dir', $cache)
        & cargo test @buildArgs
        if ($LASTEXITCODE) { throw 'Blood + Rune tests failed.' }
        if ($MeasureKernels) {
            & cargo test @buildArgs --lib timing::compare_kernels -- --ignored --nocapture --test-threads=1
            if ($LASTEXITCODE) { throw 'Numerical benchmark failed.' }
        }
        & "$PSScriptRoot/Build-Portable.ps1" -ManifestPath $manifest -BinaryName RusticCalc-BloodRune -TargetDirectory $cache
        Copy-Item -LiteralPath "$cache/$target/release/RusticCalc-BloodRune.exe","$lib/rustic_blood.dll" -Destination $stage
        & "$PSScriptRoot/Build-LicenseNotices.ps1" -Edition Rune -OutputPath "$stage/THIRD-PARTY-NOTICES-Rune.txt"
        Copy-Item -LiteralPath LICENSE,NOTICE.md,third_party/geo-ts-msk-LICENSE.txt -Destination $stage
        foreach ($notice in 'LICENSE','THIRD-PARTY-NOTICES.md','UNICODE-LICENSE.txt') {
            Copy-Item -LiteralPath "$tools/$notice" -Destination "$stage/BLOOD-$notice"
        }
        $env:PATH = $pathBefore
        & "$PSScriptRoot/Smoke-Test.ps1" -BinaryPath "$stage/RusticCalc-BloodRune.exe" -OutputDirectory 'artifacts/blood-rune' -IncludeSystemTheme
        Get-FileHash -Path "$stage/*.exe","$stage/*.dll" -Algorithm SHA256 | ForEach-Object {
            '{0}  {1}' -f $_.Hash.ToLowerInvariant(), (Split-Path -Leaf $_.Path)
        } | Set-Content -LiteralPath "$stage/SHA256SUMS.txt" -Encoding ascii
        [IO.Directory]::CreateDirectory((Split-Path -Parent $output)) | Out-Null
        Copy-Item -LiteralPath $stage -Destination $output -Recurse
    } finally { Pop-Location }
} finally {
    $env:PATH = $pathBefore
    $env:BLOOD_CPU = $cpuBefore
    $env:BLOOD_STD_STORE = $storeBefore
    $env:RUSTIC_BLOOD_LIB = $libBefore
    if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
}
