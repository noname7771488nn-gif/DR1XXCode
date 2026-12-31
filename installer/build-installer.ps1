#requires -Version 5.1
<#
  Builds the subscriber installer for DR1XXCode:

    dist\DR1XXCode-Setup.exe   - one-file installer (WinForms, per-user, no UAC)
    dist\DR1XXCode-Uninstall.exe - standalone uninstaller (also embedded in Setup)

  The installer embeds payload.zip with a SHA-256 manifest:
    DR1XXCode.exe, opencode-cli.exe, wireproxy.exe,
    DR1XXCode-Uninstall.exe, DR1XXCode.ico, README.md, LICENSE

  Requirements:
    * .NET Framework 4.x csc.exe (ships with Windows);
    * the release build of DR1XXCode.exe (built here unless -SkipBuild);
    * opencode-cli.exe and wireproxy.exe from an installed olliEcode Free
      (override with -EngineDir) - they are bundled so subscribers do not need
      anything else.

  Usage:
    powershell -ExecutionPolicy Bypass -File .\installer\build-installer.ps1
    powershell -ExecutionPolicy Bypass -File .\installer\build-installer.ps1 -SkipBuild
#>

[CmdletBinding()]
param(
  [switch]$SkipBuild,
  [string]$EngineDir = "",
  [string]$OutDir = "",
  [string]$BuildDir = "",
  [string]$TargetDir = ""
)

$ErrorActionPreference = "Stop"

$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Split-Path -Parent $here
if (-not $OutDir) { $OutDir = Join-Path $root "dist" }
if (-not $BuildDir) { $BuildDir = Join-Path $here "build" }
if (-not $EngineDir) { $EngineDir = Join-Path $env:LOCALAPPDATA "Programs\olliEcode Free" }
if (-not $TargetDir) {
  # The repo's local cargo config may redirect the target directory.
  $cargoConfig = Join-Path $root ".cargo\config.toml"
  if (Test-Path -LiteralPath $cargoConfig) {
    $line = Get-Content -LiteralPath $cargoConfig | Where-Object { $_ -match '^\s*target-dir\s*=' } | Select-Object -First 1
    if ($line -and $line -match '=\s*"([^"]+)"') { $TargetDir = $Matches[1] }
  }
  if (-not $TargetDir) { $TargetDir = Join-Path $root "target" }
}

$build = $BuildDir
$stage = Join-Path $build "stage"
$zip = Join-Path $build "payload.zip"
$source = Join-Path $here "src\Installer.cs"
$manifest = Join-Path $here "src\app.manifest"
$icon = Join-Path $root "assets\DR1XXCode.ico"
$appArt = Join-Path $root "assets\DR1XXCode.png"
$headerArt = Join-Path $root "assets\setup-sky.png"

function Write-Step([string]$Text) {
  Write-Host ""
  Write-Host "==> $Text" -ForegroundColor Cyan
}
function Write-Ok([string]$Text) {
  Write-Host "    $Text" -ForegroundColor Green
}

Write-Step "Checking the compiler and sources"
$csc = Join-Path $env:WINDIR "Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if (-not (Test-Path -LiteralPath $csc)) {
  $csc = Join-Path $env:WINDIR "Microsoft.NET\Framework\v4.0.30319\csc.exe"
}
if (-not (Test-Path -LiteralPath $csc)) { throw "csc.exe (.NET Framework 4.x) was not found." }
foreach ($file in @($source, $manifest, $icon, $appArt, $headerArt)) {
  if (-not (Test-Path -LiteralPath $file)) { throw "Missing file: $file" }
}
Write-Ok "csc: $csc"

if (-not $SkipBuild) {
  Write-Step "Building the release binary"
  & (Join-Path $root "build.ps1") build --release
  if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed." }
}

$appExe = Join-Path $TargetDir "release\DR1XXCode.exe"
if (-not (Test-Path -LiteralPath $appExe)) { throw "Release binary not found: $appExe" }
$cliCandidates = @(
  (Join-Path $EngineDir "desktop-pkg\resources\opencode-cli.exe"),
  (Join-Path $EngineDir "resources\opencode-cli.exe")
)
$cliExe = $cliCandidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $cliExe) { throw "opencode-cli.exe not found under $EngineDir (use -EngineDir)." }
$wpCandidates = @(
  (Join-Path $EngineDir "deps\wireproxy\wireproxy.exe"),
  (Join-Path $EngineDir "resources\bin\wireproxy.exe"),
  (Join-Path $EngineDir "resources\deps\wireproxy\wireproxy.exe")
)
$wpExe = $wpCandidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $wpExe) { throw "wireproxy.exe not found under $EngineDir (use -EngineDir)." }
Write-Ok "DR1XXCode.exe: $appExe"
Write-Ok "opencode-cli.exe: $cliExe"
Write-Ok "wireproxy.exe: $wpExe"

Write-Step "Staging the payload"
if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path $stage | Out-Null
New-Item -ItemType Directory -Force -Path $build | Out-Null
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Copy-Item -LiteralPath $appExe -Destination (Join-Path $stage "DR1XXCode.exe") -Force
Copy-Item -LiteralPath $cliExe -Destination (Join-Path $stage "opencode-cli.exe") -Force
Copy-Item -LiteralPath $wpExe -Destination (Join-Path $stage "wireproxy.exe") -Force
Copy-Item -LiteralPath $icon -Destination (Join-Path $stage "DR1XXCode.ico") -Force
foreach ($doc in @("README.md", "LICENSE")) {
  $from = Join-Path $root $doc
  if (Test-Path -LiteralPath $from) { Copy-Item -LiteralPath $from -Destination (Join-Path $stage $doc) -Force }
}

Write-Step "Compiling the uninstaller into the payload"
$common = @(
  "/nologo",
  "/optimize+",
  "/codepage:65001",
  "/reference:System.Windows.Forms.dll",
  "/reference:System.Drawing.dll",
  "/reference:System.IO.Compression.dll",
  "/reference:System.IO.Compression.FileSystem.dll",
  "/reference:System.ServiceProcess.dll",
  "/win32manifest:$manifest",
  "/win32icon:$icon",
  "/resource:$appArt,DR1XXCode.png",
  "/resource:$headerArt,setup-sky.png"
)
$uninstallerStage = Join-Path $stage "DR1XXCode-Uninstall.exe"
& $csc @common /target:winexe /define:UNINSTALLER "/out:$uninstallerStage" $source
if ($LASTEXITCODE -ne 0) { throw "csc failed while compiling the uninstaller." }
Write-Ok ("DR1XXCode-Uninstall.exe: " + [math]::Round((Get-Item -LiteralPath $uninstallerStage).Length / 1KB, 1) + " KB")

Write-Step "Writing the SHA-256 manifest"
$lines = New-Object System.Collections.Generic.List[string]
$stageFull = (Resolve-Path -LiteralPath $stage).Path
foreach ($file in Get-ChildItem -LiteralPath $stage -Recurse -File | Sort-Object FullName) {
  $rel = $file.FullName.Substring($stageFull.Length + 1).Replace('\', '/')
  $hash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
  $lines.Add("$hash  $rel")
}
$manifestText = ($lines -join "`r`n") + "`r`n"
[System.IO.File]::WriteAllText((Join-Path $stage "manifest.sha256"), $manifestText, (New-Object System.Text.UTF8Encoding($false)))
Write-Ok "manifest lists $($lines.Count) files"

Write-Step "Packing payload.zip"
if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory($stage, $zip, [System.IO.Compression.CompressionLevel]::Optimal, $false)
Write-Ok ("payload.zip: " + [math]::Round((Get-Item -LiteralPath $zip).Length / 1MB, 1) + " MB")

Write-Step "Compiling DR1XXCode-Setup.exe"
$setupOut = Join-Path $OutDir "DR1XXCode-Setup.exe"
& $csc @common /target:winexe "/resource:$zip,payload.zip" "/out:$setupOut" $source
if ($LASTEXITCODE -ne 0) { throw "csc failed while compiling the setup." }
$item = Get-Item -LiteralPath $setupOut
Write-Ok ("built " + $item.FullName + " (" + [math]::Round($item.Length / 1MB, 2) + " MB)")

Write-Step "Copying the standalone uninstaller"
$uninstallOut = Join-Path $OutDir "DR1XXCode-Uninstall.exe"
Copy-Item -LiteralPath $uninstallerStage -Destination $uninstallOut -Force
Write-Ok ("built " + $uninstallOut)

Write-Host ""
Write-Host "  Installer is ready: $setupOut" -ForegroundColor Green
Write-Host "  Silent install:     `"$setupOut`" --silent" -ForegroundColor DarkGray
Write-Host ""
