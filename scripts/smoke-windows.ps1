# Run on a clean, disposable Windows GitHub Actions runner only.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_OS -ne 'Windows') {
    throw 'This test requires a disposable Windows runner.'
}
$dir = Join-Path $env:LOCALAPPDATA 'Programs\GameRoute'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'GameRoute.lnk'
if ((Test-Path $dir) -or (Test-Path $shortcut)) { throw 'GameRoute already exists.' }
$setup = @(Get-ChildItem 'release\*-Setup-x64.exe')
if ($setup.Count -ne 1) { throw 'Expected one installer.' }
$proc = Start-Process -FilePath $setup[0].FullName -ArgumentList '/S' -Wait -PassThru
if ($proc.ExitCode -ne 0) { throw 'Install failed.' }
if (!(Test-Path $shortcut)) { throw 'Missing Start menu shortcut.' }
foreach ($item in @('GameRoute.exe', 'cli\gameroute.exe', 'Uninstall.exe')) {
    if (!(Test-Path (Join-Path $dir $item))) { throw "Missing $item" }
}
& "$dir\cli\gameroute.exe" demo --compare --no-history
if ($LASTEXITCODE -ne 0) { throw 'CLI demo failed.' }
$keep = Join-Path $dir 'user-file.txt'
Set-Content $keep 'Keep this file'
$proc = Start-Process -FilePath "$dir\Uninstall.exe" -ArgumentList '/S' -Wait -PassThru
if ($proc.ExitCode -ne 0) { throw 'Uninstall failed.' }
if ((Test-Path "$dir\GameRoute.exe") -or (Test-Path "$dir\cli\gameroute.exe") -or (Test-Path $shortcut)) {
    throw 'Uninstall left program files or a shortcut behind.'
}
if ((Get-Content $keep -Raw).Trim() -ne 'Keep this file') { throw 'Uninstall changed user data.' }
