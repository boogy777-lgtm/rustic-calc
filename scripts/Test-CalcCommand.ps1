[CmdletBinding()]
param([string] $CalculatorPath, [string] $WorkDirectory)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (-not $CalculatorPath) { $CalculatorPath = Join-Path $PSScriptRoot '..\target\x86_64-pc-windows-msvc\release\calc1.exe' }
if (-not $WorkDirectory) { $WorkDirectory = Join-Path ([IO.Path]::GetTempPath()) ('rustic-calc-tests-' + [guid]::NewGuid().ToString('N')) }
$root = Join-Path ([IO.Path]::GetFullPath($WorkDirectory)) ([guid]::NewGuid().ToString('N'))
$keyRoot = 'Software\RusticCalc\InstallerTests\' + [guid]::NewGuid().ToString('N')
$profileKey = $keyRoot + '\CommandProcessor'
$install = Join-Path $root 'folder (spaces) & command'
$statePath = Join-Path $install 'install-state.json'
$russianPath = Join-Path $install 'калькулятор.cmd'
$script = Join-Path $PSScriptRoot 'Set-CalcCommand.ps1'
$key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($profileKey)
$original = '@echo EXISTING_PROFILE'
$key.SetValue('AutoRun', $original, [Microsoft.Win32.RegistryValueKind]::ExpandString)
$key.Dispose()
function Assert($condition, [string] $message) { if (-not $condition) { throw $message } }
function Invoke-Setup([string] $action) {
    & $script $action -CalculatorPath $CalculatorPath -InstallDirectory $install -RegistrySubKey $profileKey
}
function Assert-Launch([string] $name, [string] $profileBody) {
    # Pass Unicode through CreateProcess, not a redirected OEM console stream.
    # Restrict PATH and the working directory to the test fixture so failure
    # cannot launch a system calculator or another user's command.
    $frame = Join-Path $root 'command test.png'
    $command = 'set "PATH=." & ' + $profileBody + ' & ' + $name + ' --mode standard --screenshot "' + $frame + '"'
    $process = Start-Process -FilePath $env:COMSPEC -WorkingDirectory $root -Wait -PassThru -ArgumentList @(
        '/d', '/s', '/c', ('"' + $command + '"')
    )
    try { Assert ($process.ExitCode -eq 0) "CMD failed to launch $name." }
    finally { $process.Dispose() }
    $bytes = [IO.File]::ReadAllBytes($frame)
    Assert ($bytes.Length -gt 100 -and [BitConverter]::ToString($bytes[0..7]) -eq '89-50-4E-47-0D-0A-1A-0A') "Missing screenshot from $name."
    Remove-Item -LiteralPath $frame
}
try {
    $empty = Invoke-Setup Status
    Assert ($null -eq $empty.SourceExecutable -and -not $empty.Registered) 'Unexpected command owner before install.'
    & $script Install -CalculatorPath $CalculatorPath -InstallDirectory $install -RegistrySubKey $profileKey -WhatIf
    Assert (-not (Test-Path -LiteralPath $install)) 'WhatIf created files.'
    Invoke-Setup Install
    $state = [IO.File]::ReadAllText($statePath) | ConvertFrom-Json
    Assert ($state.PreviousProfile.Value -ceq $original) 'Original AutoRun was not preserved.'
    Assert ($state.PreviousProfile.Kind -eq 'ExpandString') 'Registry type was not preserved.'
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($profileKey)
    $first = $key.GetValue('AutoRun', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
    $key.Dispose()
    # Recreate the v1, calc-only ownership record and check an in-place upgrade.
    Remove-Item -LiteralPath $russianPath
    $state.KnownFileHashes.PSObject.Properties.Remove('калькулятор.cmd')
    [IO.File]::WriteAllText($statePath, ($state | ConvertTo-Json -Depth 8))
    [IO.File]::WriteAllText($russianPath, '@rem EXISTING_COMMAND')
    $rejected = $false
    try { Invoke-Setup Install }
    catch {
        if ($_.Exception.Message -notlike '*unowned/modified file*') { throw }
        $rejected = $true
    }
    Assert ($rejected -and [IO.File]::ReadAllText($russianPath) -ceq '@rem EXISTING_COMMAND') 'Upgrade claimed an unrelated launcher.'
    Remove-Item -LiteralPath $russianPath
    Invoke-Setup Install
    $status = Invoke-Setup Status
    Assert ($status.Registered -and $status.LauncherExists -and $status.RussianLauncherExists) 'Upgrade did not install both commands.'
    Assert ((Get-FileHash -LiteralPath $russianPath).Hash -eq (Get-FileHash -LiteralPath (Join-Path $install 'calc.cmd')).Hash) 'Launchers differ.'
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($profileKey)
    Assert ($key.GetValue('AutoRun', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames) -ceq $first) 'Repeated install duplicated the hook.'
    $key.Dispose()
    $init = Join-Path $install 'cmd-init.cmd'
    $command = 'call "' + $init + '" & call "' + $init + '" & where calc'
    $resolved = @(& $env:COMSPEC /d /c $command)
    Assert ($LASTEXITCODE -eq 0) 'CMD command resolution failed.'
    Assert ($resolved[0] -eq (Join-Path $install 'calc.cmd')) 'calc did not resolve to the managed launcher first.'
    # Test the real profile body without touching the user's actual AutoRun key.
    $profileOutput = @(& $env:COMSPEC /d /c ($first + ' & where calc') | ForEach-Object { $_.Trim() })
    Assert ($LASTEXITCODE -eq 0) 'Combined AutoRun body failed in CMD.'
    Assert ($profileOutput -contains 'EXISTING_PROFILE') 'Existing profile was skipped.'
    Assert ($profileOutput -contains (Join-Path $install 'calc.cmd')) 'Profile body did not activate calc.'
    Assert-Launch 'calc' $first
    Assert-Launch 'калькулятор' $first
    Invoke-Setup Uninstall
    Assert (-not (Test-Path -LiteralPath $russianPath)) 'Uninstall left the Russian launcher.'
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($profileKey)
    Assert ($key.GetValue('AutoRun', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames) -ceq $original) 'Uninstall failed to restore AutoRun.'
    Assert ($key.GetValueKind('AutoRun').ToString() -eq 'ExpandString') 'Uninstall changed the registry type.'
    $key.Dispose()
    Invoke-Setup Install
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($profileKey, $true)
    $current = $key.GetValue('AutoRun', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
    $key.SetValue('AutoRun', $current + ' & @echo USER_ADDITION', [Microsoft.Win32.RegistryValueKind]::ExpandString)
    $key.Dispose()
    Invoke-Setup Install
    Invoke-Setup Uninstall
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($profileKey)
    Assert ($key.GetValue('AutoRun', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames) -ceq ($original + ' & @echo USER_ADDITION')) 'User addition was lost.'
    $key.Dispose()
    Invoke-Setup Install
    $other = Join-Path $root 'another-source.exe'
    Copy-Item -LiteralPath $CalculatorPath -Destination $other
    & $script Install -CalculatorPath $other -InstallDirectory $install -RegistrySubKey $profileKey
    Assert ((Invoke-Setup Status).SourceExecutable -eq $other) 'An edition switch did not transfer ownership.'
    & $script Uninstall -InstallDirectory $install -RegistrySubKey $profileKey -ExpectedSourcePath ([IO.Path]::GetFullPath($CalculatorPath))
    Assert (Test-Path -LiteralPath (Join-Path $install 'calc.cmd')) 'Uninstall detached another source.'
    Assert (Test-Path -LiteralPath $russianPath) 'Uninstall removed the other edition Russian launcher.'
    [IO.File]::WriteAllText($russianPath, '@rem USER_EDIT')
    & $script Uninstall -InstallDirectory $install -RegistrySubKey $profileKey -ExpectedSourcePath $other
    Assert (-not (Test-Path -LiteralPath (Join-Path $install 'calc.cmd'))) 'Owned-source uninstall failed.'
    Assert ([IO.File]::ReadAllText($russianPath) -ceq '@rem USER_EDIT') 'A modified launcher was deleted.'
    Write-Host 'PASS: isolated install, v1 upgrade, both CMD launches, uninstall, registry backup, WhatIf, user edits and source ownership.'
} finally {
    [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($keyRoot, $false)
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
}
