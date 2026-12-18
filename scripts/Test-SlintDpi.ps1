[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string] $BinaryPath,
    [string] $OutputDirectory = 'artifacts\screenshots'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$BinaryPath = [IO.Path]::GetFullPath($BinaryPath)
$run = Join-Path ([IO.Path]::GetFullPath($OutputDirectory)) ('slint-dpi-' + [guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($run) | Out-Null
$previous = $env:SLINT_SCALE_FACTOR
# The menu grows with GDI font metrics and can widen the compact client.
# Measure the bar from its bottom rule so the body remains independently tested.
$bodyHeight = @{ standard = 386; coordinates = 529 }
$standardAt96 = 0
$count = 0
try {
    foreach ($dpi in @(96, 72, 120, 144, 168, 192, 240, 288, 384)) {
        $factor = $dpi / 96.0
        $env:SLINT_SCALE_FACTOR = $factor.ToString([Globalization.CultureInfo]::InvariantCulture)
        foreach ($mode in @('standard', 'coordinates')) {
            $file = Join-Path $run "$dpi-$mode.png"
            $p = Start-Process -FilePath $BinaryPath -ArgumentList @(
                '--mode', $mode, '--theme', 'dark', '--lang', 'ru', '--screenshot', ('"' + $file + '"')
            ) -PassThru
            try {
                if (-not $p.WaitForExit(15000)) { $p.Kill(); throw "Slint DPI capture timed out: $dpi/$mode" }
                if (Test-Path -LiteralPath "$file.error") {
                    throw "Slint DPI capture failed: $dpi/$mode. $([IO.File]::ReadAllText("$file.error"))"
                }
                if ($p.ExitCode -ne 0) { throw "Slint DPI capture failed: $dpi/$mode, exit $($p.ExitCode)." }
            } finally {
                $p.Dispose()
            }
            $bitmap = [Drawing.Bitmap]::new($file)
            try {
                $scale = if ($factor -gt 1.0) { [Math]::Pow($factor, 1.0 / 3.0) } else { $factor }
                $panel = $bitmap.GetPixel(1, 0).ToArgb()
                $rule = 1
                while ($rule -lt $bitmap.Height -and $bitmap.GetPixel(1, $rule).ToArgb() -eq $panel) { $rule++ }
                $bar = $rule + 1
                if ($bar -lt (25 * $scale) -or $bar -gt (42 * $scale)) {
                    throw "Slint menu missing or incorrectly scaled at $dpi/${mode}: $bar px."
                }
                # client_size rounds the logical menu height upwards before scaling.
                $expectedHeight = [Math]::Round($bodyHeight[$mode] * $scale + $bar)
                if ([Math]::Abs($bitmap.Height - $expectedHeight) -gt 2) {
                    throw "Slint height at $dpi/${mode}: expected $expectedHeight (+/-2), got $($bitmap.Height)."
                }
                if ($mode -eq 'coordinates') {
                    $expectedWidth = [Math]::Round(900 * $scale)
                    if ($bitmap.Width -ne $expectedWidth) {
                        throw "Slint coordinate width at $dpi DPI: expected $expectedWidth, got $($bitmap.Width)."
                    }
                } else {
                    if ($dpi -eq 96) { $standardAt96 = $bitmap.Width }
                    # Width includes the larger of the measured English and Russian bars.
                    # Allow for per-glyph rounding, but never a keypad smaller than 287 + 2x10.
                    $logicalWidth = $bitmap.Width / $scale
                    if ($logicalWidth -lt 306 -or $logicalWidth -gt 365 -or [Math]::Abs($logicalWidth - $standardAt96) -gt 25) {
                        throw "Slint compact width at $dpi DPI: $($bitmap.Width) pixels ($logicalWidth dp)."
                    }
                }
            } finally {
                $bitmap.Dispose()
            }
            $count++
        }
    }
} finally {
    $env:SLINT_SCALE_FACTOR = $previous
}
Write-Host "PASS: $count synthetic Slint captures at nine backend scales. No physical DPI change tested. Artifacts: $run"
