# Build helper for DR1XXCode (portable version).
# Usage: .\scripts\build.ps1 [build|check|test|run|...] [extra cargo args]
# All arguments are forwarded to cargo, e.g.:
#   .\scripts\build.ps1 build --release
param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$CargoArgs
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $root
if (-not $CargoArgs -or $CargoArgs.Count -eq 0) { $CargoArgs = @("build") }
& cargo @CargoArgs
exit $LASTEXITCODE
