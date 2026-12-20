<#
.SYNOPSIS
  Interactive PowerShell installer for OpenMBS (Windows x64).
  Installs binaries, saves user preferences, optionally adds to PATH,
  and creates Start Menu (Windows Search) and Desktop shortcuts.
#>
[CmdletBinding()]
param(
    [string]$SourceDir = $PSScriptRoot,
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA 'Programs\OpenMBS'),
    [ValidateSet('ImperialUS', 'MetricSI')][string]$UnitSystem,
    [ValidateSet('LRFD', 'ASD')][string]$DesignMethod,
    [switch]$AddToPath,
    [switch]$NoDesktopShortcut,
    [switch]$Unattended
)

$ErrorActionPreference = 'Stop'

$desktopSrc = Join-Path $SourceDir 'openmbs-desktop.exe'
$cliSrc = Join-Path $SourceDir 'openmbs.exe'
if (-not (Test-Path $desktopSrc) -or -not (Test-Path $cliSrc)) {
    throw "Required binaries (openmbs-desktop.exe, openmbs.exe) were not found in '$SourceDir'."
}

if (-not $Unattended) {
    Write-Host "=== OpenMBS Windows x64 Installer ===" -ForegroundColor Cyan
    Write-Host "Install folder: $InstallDir"

    if (-not $UnitSystem) {
        $u = Read-Host "Default units [1] US Customary (ft, lb, mph, psf)  [2] Metric SI (m, kg, m/s, kPa) (default: 1)"
        $UnitSystem = if ($u -eq '2') { 'MetricSI' } else { 'ImperialUS' }
    }
    if (-not $DesignMethod) {
        $d = Read-Host "Default design method [1] LRFD  [2] ASD (default: 1)"
        $DesignMethod = if ($d -eq '2') { 'ASD' } else { 'LRFD' }
    }
    if (-not $PSBoundParameters.ContainsKey('AddToPath')) {
        $p = Read-Host "Add OpenMBS CLI (openmbs.exe) to user PATH? [y/N]"
        $AddToPath = ($p -match '^(y|yes)$')
    }
    if (-not $PSBoundParameters.ContainsKey('NoDesktopShortcut')) {
        $ds = Read-Host "Create Desktop shortcut? [Y/n]"
        $NoDesktopShortcut = ($ds -match '^(n|no)$')
    }
} else {
    if (-not $UnitSystem) { $UnitSystem = 'ImperialUS' }
    if (-not $DesignMethod) { $DesignMethod = 'LRFD' }
}

New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
Copy-Item -Path $desktopSrc, $cliSrc -Destination $InstallDir -Force
foreach ($extra in @('LICENSE', 'README.md', 'openmbs-logo.ico')) {
    $p = Join-Path $SourceDir $extra
    if (Test-Path $p) { Copy-Item -Path $p -Destination $InstallDir -Force }
}
$examplesSrc = Join-Path $SourceDir 'examples'
if (Test-Path $examplesSrc) {
    Copy-Item -Path $examplesSrc -Destination (Join-Path $InstallDir 'examples') -Recurse -Force
}

# Save user preferences
$prefsDir = Join-Path $env:APPDATA 'OpenMBS'
New-Item -ItemType Directory -Path $prefsDir -Force | Out-Null
$prefs = [ordered]@{
    unit_system   = $UnitSystem
    design_method = $DesignMethod
    install_dir   = $InstallDir
} | ConvertTo-Json -Depth 2
Set-Content -Path (Join-Path $prefsDir 'preferences.json') -Value $prefs -Encoding UTF8

# Shortcuts: Start Menu (Windows Search) + optional Desktop
$shell = New-Object -ComObject WScript.Shell
$desktopExe = Join-Path $InstallDir 'openmbs-desktop.exe'
$iconPath = Join-Path $InstallDir 'openmbs-logo.ico'
$iconLoc = if (Test-Path $iconPath) { "$iconPath,0" } else { "$desktopExe,0" }

$startMenuDir = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\OpenMBS'
New-Item -ItemType Directory -Path $startMenuDir -Force | Out-Null
$smLink = $shell.CreateShortcut((Join-Path $startMenuDir 'OpenMBS.lnk'))
$smLink.TargetPath = $desktopExe
$smLink.WorkingDirectory = $InstallDir
$smLink.IconLocation = $iconLoc
$smLink.Description = 'Pre-Engineered Metal Building Design, Analysis & Drafting'
$smLink.Save()

if (-not $NoDesktopShortcut) {
    $dtLink = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Desktop')) 'OpenMBS.lnk'))
    $dtLink.TargetPath = $desktopExe
    $dtLink.WorkingDirectory = $InstallDir
    $dtLink.IconLocation = $iconLoc
    $dtLink.Description = 'OpenMBS PEB Workbench'
    $dtLink.Save()
}

# Optional user PATH update
if ($AddToPath) {
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (-not $userPath) { $userPath = '' }
    $parts = $userPath -split ';' | Where-Object { $_ -ne '' }
    if ($parts -notcontains $InstallDir) {
        $newPath = (($parts + $InstallDir) -join ';')
        [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
        Write-Host "Added '$InstallDir' to your user PATH (open a new terminal to use 'openmbs')." -ForegroundColor Green
    }
}

Write-Host ""
Write-Host "OpenMBS installed to: $InstallDir" -ForegroundColor Green
Write-Host "Preferences saved to: $(Join-Path $prefsDir 'preferences.json')"
Write-Host "Start Menu shortcut created for Windows Search."
if (-not $NoDesktopShortcut) { Write-Host "Desktop shortcut created." }
