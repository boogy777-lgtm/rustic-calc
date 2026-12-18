[CmdletBinding()]
param([Parameter(Mandatory = $true)][string] $UiDirectory)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

# Win32 and GPUI capture GetWindowRect. Slint and Rune capture the client.
# Recover the former's client area using Win32's own frame style and DPI.
if (-not ('RusticCalcFrame' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public struct RusticCalcFrame {
    public int Left, Top, Right, Bottom;
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] static extern uint GetDpiForSystem();
    [DllImport("user32.dll")] static extern bool AdjustWindowRectExForDpi(
        ref RusticCalcFrame rect, uint style, bool menu, uint exStyle, uint dpi);
    public static RusticCalcFrame Measure() {
        var previous = SetThreadDpiAwarenessContext(new IntPtr(-3)); // per-monitor aware
        if (previous == IntPtr.Zero) throw new InvalidOperationException("Cannot query desktop DPI.");
        try {
            var frame = new RusticCalcFrame();
            const uint WS_OVERLAPPEDWINDOW = 0x00CF0000;
            if (!AdjustWindowRectExForDpi(ref frame, WS_OVERLAPPEDWINDOW, false, 0, GetDpiForSystem()))
                throw new InvalidOperationException("Cannot measure the Windows frame.");
            return frame;
        } finally {
            SetThreadDpiAwarenessContext(previous);
        }
    }
}
'@
}
$frame = [RusticCalcFrame]::Measure()

# Probe interior regions in percentages of the standard client. Compare to the
# corresponding Win32 render, avoiding text, borders, gloss and rounded corners.
$regions = [ordered]@{
    menu       = @{ X = 10, 30, 50, 70, 90; Y = 1.0 }
    background = @{ X = 1.5, 98.5; Y = 16, 50, 80, 95 }
    display    = @{ X = 20, 40, 60; Y = 14, 19, 24 }
    memory     = @{ X = 14, 32, 50, 68, 86; Y = 31.5 }
    digits     = @{ X = 14, 32, 50; Y = 55, 66.75, 78.5 }
    operators  = @{ X = 68, 86; Y = 55, 66.75 }
    equals     = @{ X = 83, 89; Y = 81, 92 }
}

function Read-ClientSample([string] $path, [RusticCalcFrame] $border) {
    $bmp = [Drawing.Bitmap]::new($path)
    try {
        $width = $bmp.Width + $border.Left - $border.Right
        $height = $bmp.Height + $border.Top - $border.Bottom
        $name = [IO.Path]::GetFileName($path)
        # All three calculator modes launch with a right-aligned zero.
        # Scan through its middle, inside the display and clear of the border.
        if ($name -match '-(standard|scientific|programmer)(-en)?\.png$') {
            $middle = if ($Matches[1] -eq 'programmer') { 0.162 } else { 0.19 }
            $y = [int]($height * $middle) - $border.Top
            $background = $bmp.GetPixel([int]($width / 2) - $border.Left, $y).G
            $ink = 0
            for ($x = [int]($width * 0.85); $x -lt [int]($width * 0.968); $x++) {
                $pixel = $bmp.GetPixel($x - $border.Left, $y)
                if ([Math]::Abs([int]$pixel.G - $background) -ge 80) { $ink++ }
            }
            if ($ink -lt 2) { throw "Missing right-aligned zero in $path." }
        }
        $samples = @{}
        if ($name -like '*-standard*.png') {
            foreach ($name in $regions.Keys) {
                $samples[$name] = @(foreach ($y in $regions[$name].Y) {
                    foreach ($x in $regions[$name].X) {
                        $bmp.GetPixel([int]($width * $x / 100) - $border.Left, [int]($height * $y / 100) - $border.Top)
                    }
                })
            }
        }
        return @{ Width = $width; Height = $height; Colors = $samples }
    } finally {
        $bmp.Dispose()
    }
}

$runs = @{}
foreach ($edition in @('Win32', 'Slint', 'GPUI', 'Rune')) {
    $run = @(Get-ChildItem -LiteralPath (Join-Path $UiDirectory $edition) -Directory -Filter 'smoke-*')
    if ($run.Count -ne 1) { throw "Expected one smoke run for $edition in $UiDirectory." }
    $runs[$edition] = $run[0].FullName
}

$count = 0
$colorCount = 0
foreach ($image in Get-ChildItem -LiteralPath $runs.Win32 -File -Filter '*.png') {
    $reference = Read-ClientSample $image.FullName $frame
    foreach ($edition in @('Slint', 'GPUI', 'Rune')) {
        $border = if ($edition -eq 'GPUI') { $frame } else { [RusticCalcFrame]::new() }
        $actual = Read-ClientSample (Join-Path $runs[$edition] $image.Name) $border
        $label = "$edition/$($image.Name)"
        if ([Math]::Abs($actual.Width - $reference.Width) -gt 2 -or [Math]::Abs($actual.Height - $reference.Height) -gt 2) {
            throw "$label client $($actual.Width)x$($actual.Height) differs from Win32 $($reference.Width)x$($reference.Height)."
        }
        if ($reference.Colors.Count) { $colorCount++ }
        foreach ($name in $reference.Colors.Keys) {
            $pixels = $reference.Colors[$name]
            $matched = 0
            for ($i = 0; $i -lt $pixels.Count; $i++) {
                $a = $pixels[$i]
                $b = $actual.Colors[$name][$i]
                if ([Math]::Abs($a.R - $b.R) -le 6 -and [Math]::Abs($a.G - $b.G) -le 6 -and [Math]::Abs($a.B - $b.B) -le 6) {
                    $matched++
                }
            }
            if ($matched * 2 -lt $pixels.Count) {
                throw "$label region $name differs from Win32 ($matched/$($pixels.Count) interior samples matched)."
            }
        }
        $count++
    }
}
if (-not $colorCount) { throw "No standard-mode Win32 screenshots in $UiDirectory." }
Write-Host "PASS: $count client sizes and $colorCount standard mode palettes compared to Win32."
