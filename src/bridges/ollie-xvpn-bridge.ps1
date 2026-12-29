#requires -Version 5.1
<#
  X-VPN bridge for olliEcode.

  Drives the installed Microsoft Store X-VPN app through UI Automation:
  opens the window, selects a protocol on the Protocol tab, disconnects,
  reconnects, verifies the result, and closes the window again.

  This is intentionally a separate file so it can be tested and changed
  without touching Electron or the renderer.

  Usage:
    powershell -NoProfile -ExecutionPolicy Bypass -File .\ollie-xvpn-bridge.ps1 -Action Status
    powershell -NoProfile -ExecutionPolicy Bypass -File .\ollie-xvpn-bridge.ps1 -Action Restart -Protocol TCP

  Status never launches X-VPN and never touches its window; it reports what is
  already running. Restart launches the app if needed, drives the Protocol ->
  TCP disconnect/connect sequence, verifies the result, and minimizes the
  window.

  SW_HIDE is deliberately not used. Hiding a UWP window suspends the app, and
  Windows terminates a suspended app after a short grace period, which drops
  the tunnel. A minimized window stays in the normal lifecycle, so xvpn.exe
  and the connection survive.
#>

[CmdletBinding()]
param(
  [ValidateSet("Status", "Restart")]
  [string]$Action = "Status",
  [string]$Protocol = "TCP",
  [Alias("Location")]
  [string]$LocationName = "",
  [int]$TimeoutSec = 45,
  [switch]$KeepOpen,
  [switch]$NoRetry
)

$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$OutputEncoding = [System.Text.Encoding]::UTF8
$script:steps = New-Object System.Collections.Generic.List[string]
$script:root = $null
$script:window = $null
$script:installed = $false
$script:running = $false
$script:started = $false
$script:selectedLocation = $null

# The X-VPN window follows the Windows display language, so every label we
# look up has an English and a Russian form. Cyrillic is written as \uXXXX
# escapes so this file stays pure ASCII and works without a BOM.
$script:Patterns = @{
  LocationTab  = '^(Location|\u041c\u0435\u0441\u0442\u043e\u043f\u043e\u043b\u043e\u0436\u0435\u043d\u0438\u0435)$'
  AllLocations = '^(All Locations|\u0412\u0441\u0435\u0020\u043c\u0435\u0441\u0442\u043e\u043f\u043e\u043b\u043e\u0436\u0435\u043d\u0438\u044f)$'
  ProtocolTab  = '^(Protocol|\u041f\u0440\u043e\u0442\u043e\u043a\u043e\u043b)$'
  ProtocolLine = '^(?:Protocol|\u041f\u0440\u043e\u0442\u043e\u043a\u043e\u043b)\s*:\s*(.+)$'
  Connect      = '^(Connect|\u041f\u043e\u0434\u043a\u043b\u044e\u0447\u0438\u0442\u044c|\u041f\u043e\u0434\u043a\u043b\u044e\u0447\u0438\u0442\u044c\u0441\u044f)$'
  Disconnect   = '^(Disconnect|\u041e\u0442\u043a\u043b\u044e\u0447\u0438\u0442\u044c)$'
  Cancel       = '^(Cancel|\u041e\u0442\u043c\u0435\u043d\u0430|\u041e\u0442\u043c\u0435\u043d\u0438\u0442\u044c)$'
  Retry        = '^(Retry|\u041f\u043e\u0432\u0442\u043e\u0440\u0438\u0442\u044c)$'
  Close        = '^(Close|\u0417\u0430\u043a\u0440\u044b\u0442\u044c|OK|\u041e\u041a|\u041e\u043a)$'
  Contact      = '^(Contact Us|\u0421\u0432\u044f\u0437\u0430\u0442\u044c\u0441\u044f\u0020\u0441\u0020\u043d\u0430\u043c\u0438)$'
  VpnOn        = '^(VPN is ON|VPN\s+\u0432\u043a\u043b\u044e\u0447\u0435\u043d|VPN\s+\u0432\u043a\u043b\u044e\u0447\u0451\u043d)$'
}

function Add-Step([string]$Text) {
  $script:steps.Add($Text)
}

function Write-Result($Result) {
  $payload = [ordered]@{
    ok        = [bool]$Result.ok
    action    = $Action
    installed = [bool]$script:installed
    running   = [bool]$script:running
    connected = $Result.connected
    protocol  = $Result.protocol
    location  = $script:selectedLocation
    changed   = [bool]$Result.changed
    started   = [bool]$Result.started
    hidden    = [bool]$Result.hidden
    error     = $Result.error
    steps     = @($script:steps)
  }
  $payload | ConvertTo-Json -Compress -Depth 6
}

function Stop-WithError([string]$Message) {
  Write-Result ([pscustomobject]@{
    ok = $false
    connected = $false
    protocol = $null
    changed = $false
    started = [bool]$script:started
    hidden = $false
    error = $Message
  })
  exit 1
}

Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class XvpnWin32 {
  public delegate bool EnumProc(IntPtr hWnd, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr parent, EnumProc cb, IntPtr lParam);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder sb, int max);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, StringBuilder sb, int max);

  [StructLayout(LayoutKind.Sequential)]
  public struct RECT {
    public int Left;
    public int Top;
    public int Right;
    public int Bottom;
  }

  static bool IsCore(IntPtr h) {
    var cls = new StringBuilder(256);
    GetClassName(h, cls, 256);
    return cls.ToString() == "Windows.UI.Core.CoreWindow";
  }

  static bool IsFrame(IntPtr h) {
    var cls = new StringBuilder(256);
    GetClassName(h, cls, 256);
    return cls.ToString() == "ApplicationFrameWindow";
  }

  static bool HasXvpnTitle(IntPtr h) {
    var txt = new StringBuilder(256);
    GetWindowText(h, txt, 256);
    return txt.ToString().IndexOf("X-VPN", StringComparison.OrdinalIgnoreCase) >= 0;
  }

  static bool IsXvpnProcess(IntPtr h) {
    uint pid;
    GetWindowThreadProcessId(h, out pid);
    try {
      return System.Diagnostics.Process.GetProcessById((int)pid).ProcessName.Equals("xvpn", StringComparison.OrdinalIgnoreCase);
    } catch {
      return false;
    }
  }

  // X-VPN can be hosted directly in its own CoreWindow or inside an
  // ApplicationFrameHost window. The UIA tree only exists in the CoreWindow,
  // while show/hide must be applied to the top-level host.
  public static IntPtr FindHostWindow() {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      if (!HasXvpnTitle(h)) return true;
      if (IsCore(h) && IsXvpnProcess(h)) {
        found = h;
        return false;
      }
      if (IsFrame(h) && FindCore(h) != IntPtr.Zero) {
        found = h;
        return false;
      }
      return true;
    }, IntPtr.Zero);
    return found;
  }

  public static IntPtr FindCore(IntPtr host) {
    if (host == IntPtr.Zero) return IntPtr.Zero;
    if (IsCore(host)) return host;

    IntPtr found = IntPtr.Zero;
    EnumChildWindows(host, (h, l) => {
      if (IsCore(h) && HasXvpnTitle(h)) {
        found = h;
        return false;
      }
      return true;
    }, IntPtr.Zero);
    return found;
  }
}
"@

function Get-XvpnPackage {
  $package = Get-AppxPackage -Name "*X-VPN*" -ErrorAction SilentlyContinue | Select-Object -First 1
  if (-not $package) { return $null }

  $manifestPath = Join-Path $package.InstallLocation "AppxManifest.xml"
  if (-not (Test-Path -LiteralPath $manifestPath)) { return $null }

  [xml]$manifest = Get-Content -LiteralPath $manifestPath -Raw
  $appId = $manifest.Package.Applications.Application.Id
  if (-not $appId) { return $null }

  return [pscustomobject]@{
    FamilyName = $package.PackageFamilyName
    AppId      = $appId
    Aumid      = "$($package.PackageFamilyName)!$appId"
    InstallDir = $package.InstallLocation
  }
}

function Get-XvpnWindow {
  $hostHandle = [XvpnWin32]::FindHostWindow()
  if ($hostHandle -eq [IntPtr]::Zero) { return $null }

  $coreHandle = [XvpnWin32]::FindCore($hostHandle)
  if ($coreHandle -eq [IntPtr]::Zero) { return $null }

  $processId = 0
  [XvpnWin32]::GetWindowThreadProcessId($coreHandle, [ref]$processId) | Out-Null
  $process = Get-Process -Id ([int]$processId) -ErrorAction SilentlyContinue

  return [pscustomobject]@{
    Process = $process
    Host    = $hostHandle
    Handle  = $coreHandle
  }
}

function Stop-XvpnProcess {
  $processes = Get-Process -Name "xvpn" -ErrorAction SilentlyContinue
  if (-not $processes) { return $true }

  foreach ($process in $processes) {
    try { Stop-Process -Id $process.Id -Force -ErrorAction Stop } catch { }
  }

  $deadline = (Get-Date).AddSeconds(8)
  while ((Get-Date) -lt $deadline) {
    if (-not (Get-Process -Name "xvpn" -ErrorAction SilentlyContinue)) { break }
    Start-Sleep -Milliseconds 300
  }

  if (Get-Process -Name "xvpn" -ErrorAction SilentlyContinue) {
    # Some X-VPN builds run in an AppContainer that rejects TerminateProcess.
    Add-Step "xvpn process is protected; reactivating instead of killing"
    return $false
  }

  Add-Step "stale xvpn process stopped"
  return $true
}

function Start-Xvpn {
  $package = Get-XvpnPackage
  if (-not $package) { Stop-WithError "X-VPN is not installed for this user." }

  Add-Step "launch: $($package.Aumid)"
  Start-Process -FilePath "explorer.exe" -ArgumentList "shell:AppsFolder\$($package.Aumid)" | Out-Null

  # X-VPN is a UWP app: a cold start can take tens of seconds before its
  # WebView window appears. Activation can also silently no-op while Windows
  # is still tearing down a suspended instance, so try once more after a pause.
  $deadline = (Get-Date).AddSeconds(40)
  $attempt = 0
  while ($true) {
    while ((Get-Date) -lt $deadline) {
      Start-Sleep -Milliseconds 500
      $window = Get-XvpnWindow
      if ($window) { return $window }
    }

    $attempt++
    if ($attempt -ge 2) { break }

    Add-Step "window not ready; second launch attempt"
    Start-Sleep -Seconds 2
    Start-Process -FilePath "explorer.exe" -ArgumentList "shell:AppsFolder\$($package.Aumid)" | Out-Null
    $deadline = (Get-Date).AddSeconds(30)
  }
  Stop-WithError "X-VPN did not open a window in time."
}

function Set-UiRoot($Window) {
  try {
    $script:root = [System.Windows.Automation.AutomationElement]::FromHandle($Window.Handle)
  } catch {
    $script:root = $null
  }
}

function Test-UiReady {
  if (-not $script:root) { return $false }
  try {
    if (Find-TextRegex $script:Patterns.VpnOn) { return $true }
    if (Find-ButtonRegex $script:Patterns.Disconnect) { return $true }
    if (Find-ButtonRegex $script:Patterns.Connect) { return $true }
    if (Find-ButtonRegex $script:Patterns.Cancel) { return $true }
    return [bool](Find-TextRegex $script:Patterns.ProtocolTab)
  } catch {
    # ElementNotAvailable means the window died underneath us; the caller
    # restarts the app instead of reporting a dead tree as "disconnected".
    return $false
  }
}

function Wait-UiReady([int]$Seconds) {
  $deadline = (Get-Date).AddSeconds($Seconds)
  while ((Get-Date) -lt $deadline) {
    if (Test-UiReady) { return $true }
    Start-Sleep -Milliseconds 500
  }
  return $false
}

function Show-XvpnWindow($Window) {
  $handle = $Window.Host
  if ([XvpnWin32]::IsIconic($handle)) {
    [XvpnWin32]::ShowWindow($handle, 9) | Out-Null
    Start-Sleep -Milliseconds 500
  } elseif (-not [XvpnWin32]::IsWindowVisible($handle)) {
    [XvpnWin32]::ShowWindow($handle, 5) | Out-Null
    Start-Sleep -Milliseconds 500
  }
  [XvpnWin32]::SetForegroundWindow($handle) | Out-Null
}

function Hide-XvpnWindow($Window) {
  if (-not $Window) { return $false }
  try {
    $handle = $Window.Host

    # SW_MINIMIZE keeps the window in the normal lifecycle, so the UWP app is
    # not suspended and the tunnel survives. SW_HIDE suspends it, and Windows
    # terminates a suspended UWP app after a short grace period.
    [XvpnWin32]::ShowWindow($handle, 6) | Out-Null
    Start-Sleep -Milliseconds 700

    if ([XvpnWin32]::IsIconic($handle) -or -not [XvpnWin32]::IsWindowVisible($handle)) {
      Add-Step "window minimized"
      return $true
    }

    # Fallback for builds whose window ignores minimize: park it outside the
    # virtual desktop. SWP_NOSIZE (0x1) | SWP_NOZORDER (0x4) | SWP_NOACTIVATE (0x10).
    $moved = [XvpnWin32]::SetWindowPos($handle, [IntPtr]::Zero, -32000, -32000, 0, 0, 0x0015)
    Start-Sleep -Milliseconds 600
    if (-not $moved) {
      Add-Step "window hide failed"
      return $false
    }

    $rect = New-Object "XvpnWin32+RECT"
    [XvpnWin32]::GetWindowRect($handle, [ref]$rect) | Out-Null
    if ($rect.Right -gt -10000) {
      Add-Step "window still on screen at $($rect.Left),$($rect.Top)"
      return $false
    }

    Add-Step "window moved off-screen"
    return $true
  } catch {
    Add-Step "window hide failed: $($_.Exception.Message)"
    return $false
  }
}

function Find-Node([string]$Name, $ControlType) {
  if (-not $script:root) { return $null }
  try {
    $nameCondition = New-Object System.Windows.Automation.PropertyCondition(
      [System.Windows.Automation.AutomationElement]::NameProperty,
      $Name
    )
    if (-not $ControlType) {
      return $script:root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $nameCondition)
    }
    $typeCondition = New-Object System.Windows.Automation.PropertyCondition(
      [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
      $ControlType
    )
    $condition = New-Object System.Windows.Automation.AndCondition($nameCondition, $typeCondition)
    return $script:root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
  } catch {
    # The UIA element died between polls (app suspended or window replaced).
    return $null
  }
}

function Find-Text([string]$Name) {
  return Find-Node $Name ([System.Windows.Automation.ControlType]::Text)
}

function Find-Button([string]$Name) {
  return Find-Node $Name ([System.Windows.Automation.ControlType]::Button)
}

function Find-NodeRegex([string]$Pattern, $ControlType) {
  if (-not $script:root) { return $null }
  try {
    $typeCondition = New-Object System.Windows.Automation.PropertyCondition(
      [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
      $ControlType
    )
    $nodes = $script:root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $typeCondition)
    for ($i = 0; $i -lt $nodes.Count; $i++) {
      $node = $nodes.Item($i)
      $name = [string]$node.Current.Name
      if ($name -and ($name -match $Pattern)) { return $node }
    }
  } catch {
    # ElementNotAvailable while the WebView is replacing its tree.
  }
  return $null
}

function Find-TextRegex([string]$Pattern) {
  return Find-NodeRegex $Pattern ([System.Windows.Automation.ControlType]::Text)
}

function Find-ButtonRegex([string]$Pattern) {
  return Find-NodeRegex $Pattern ([System.Windows.Automation.ControlType]::Button)
}

function Get-ProtocolText {
  if (-not $script:root) { return $null }
  try {
    $condition = New-Object System.Windows.Automation.PropertyCondition(
      [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
      [System.Windows.Automation.ControlType]::Text
    )
    $texts = $script:root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)
    for ($i = 0; $i -lt $texts.Count; $i++) {
      $name = [string]$texts.Item($i).Current.Name
      if ($name -match $script:Patterns.ProtocolLine) {
        return $Matches[1].Trim()
      }
    }
  } catch { }
  return $null
}

function Test-Connected {
  if (Find-ButtonRegex $script:Patterns.Disconnect) { return $true }
  return [bool](Find-TextRegex $script:Patterns.VpnOn)
}

function Test-ErrorDialog {
  if (Find-ButtonRegex $script:Patterns.Retry) { return $true }
  if (Find-ButtonRegex $script:Patterns.Contact) { return $true }
  if (Find-ButtonRegex $script:Patterns.Close) { return $true }
  return $false
}

function Wait-For([scriptblock]$Probe, [int]$Seconds, [string]$Description) {
  $deadline = (Get-Date).AddSeconds($Seconds)
  while ((Get-Date) -lt $deadline) {
    $value = & $Probe
    if ($value) { return $value }
    Start-Sleep -Milliseconds 400
  }
  Add-Step "timeout: $Description"
  return $null
}

function Invoke-Node($Node) {
  if (-not $Node) { return $false }
  try {
    $pattern = $Node.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
    $pattern.Invoke()
    return $true
  } catch { }
  try {
    $pattern = $Node.GetCurrentPattern([System.Windows.Automation.LegacyIAccessiblePattern]::Pattern)
    $pattern.DoDefaultAction()
    return $true
  } catch { }
  return $false
}

function Invoke-Climb($Node) {
  $current = $Node
  $walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker
  for ($depth = 0; $depth -lt 4 -and $current; $depth++) {
    if (Invoke-Node $current) { return $true }
    $current = $walker.GetParent($current)
  }
  return $false
}

function Open-LocationTab {
  $label = Wait-For { Find-TextRegex $script:Patterns.LocationTab } 15 "Location tab"
  if (-not $label) { throw "The Location tab was not found in the X-VPN window." }

  if (-not (Invoke-Climb $label)) {
    throw "Could not activate the Location tab."
  }
  Add-Step "location tab opened"

  if (-not (Wait-For { Find-TextRegex $script:Patterns.AllLocations } 10 "location list")) {
    throw "The location list did not appear."
  }
}

function Select-Location([string]$Name) {
  Open-LocationTab

  $node = Wait-For { Find-Text $Name } 10 "location $Name"
  if (-not $node) { throw "The $Name location was not found." }

  if (-not (Invoke-Climb $node)) {
    throw "Could not select the $Name location."
  }
  $script:selectedLocation = $Name
  Add-Step "location selected: $Name"
  Start-Sleep -Milliseconds 900
}

function Dismiss-Error {
  $close = Find-ButtonRegex $script:Patterns.Close
  if ($close) {
    if (Invoke-Climb $close) {
      Add-Step "dialog dismissed"
      Start-Sleep -Milliseconds 800
      return $true
    }
  }

  # A failed X-VPN connection shows a dialog with only "Contact Us" and
  # "Retry" (or their Russian equivalents). Retry closes it and starts a new
  # attempt; the caller cancels that attempt afterwards.
  $retry = Find-ButtonRegex $script:Patterns.Retry
  if ($retry) {
    if (Invoke-Climb $retry) {
      Add-Step "error dialog acknowledged"
      $deadline = (Get-Date).AddSeconds(5)
      while ((Get-Date) -lt $deadline) {
        if (-not (Find-ButtonRegex $script:Patterns.Retry)) { break }
        Start-Sleep -Milliseconds 200
      }
      Start-Sleep -Milliseconds 800
      return $true
    }
  }
  return $false
}

function Stop-ConnectingAttempt {
  $cancel = Find-ButtonRegex $script:Patterns.Cancel
  if (-not $cancel) { return $false }
  if (-not (Invoke-Climb $cancel)) { return $false }
  Add-Step "pending connection cancelled"
  Wait-For { Find-ButtonRegex $script:Patterns.Connect } 12 "Connect after Cancel" | Out-Null
  Start-Sleep -Milliseconds 500
  return $true
}

function Clear-TransientState {
  for ($i = 0; $i -lt 6; $i++) {
    if (Dismiss-Error) { continue }
    if (Stop-ConnectingAttempt) { continue }
    break
  }
}

function Open-ProtocolTab {
  if (Find-Text $Protocol) {
    Add-Step "protocol tab already open"
    return
  }

  $label = Wait-For { Find-TextRegex $script:Patterns.ProtocolTab } 15 "Protocol tab"
  if (-not $label) { throw "The Protocol tab was not found in the X-VPN window." }

  if (-not (Invoke-Climb $label)) {
    throw "Could not activate the Protocol tab."
  }
  Add-Step "protocol tab opened"

  if (-not (Wait-For { Find-Text $Protocol } 10 "protocol card $Protocol")) {
    throw "The $Protocol protocol card did not appear."
  }
}

function Select-Protocol {
  Open-ProtocolTab

  $current = Get-ProtocolText
  if ($current -eq $Protocol) {
    Add-Step "protocol already $Protocol"
    return $false
  }

  $card = Find-Text $Protocol
  if (-not $card) { throw "The $Protocol protocol card was not found." }

  if (-not (Invoke-Climb $card)) {
    throw "Could not select the $Protocol protocol."
  }
  Add-Step "protocol selected: $Protocol"

  Start-Sleep -Milliseconds 1200
  $after = Get-ProtocolText
  if ($after -ne $Protocol) {
    # Some builds need a second tap before the active card updates.
    $card = Find-Text $Protocol
    if ($card) { Invoke-Climb $card | Out-Null }
    Start-Sleep -Milliseconds 1200
    $after = Get-ProtocolText
  }
  if ($after -ne $Protocol) {
    throw "X-VPN did not switch to $Protocol (shows $after)."
  }
  Add-Step "protocol verified: $Protocol"
  return $true
}

function Wait-Connected([int]$Seconds) {
  $deadline = (Get-Date).AddSeconds($Seconds)
  while ((Get-Date) -lt $deadline) {
    if (Test-Connected) { return "connected" }
    if (Test-ErrorDialog) { return "error" }
    Start-Sleep -Milliseconds 400
  }
  return "timeout"
}

function Restart-Connection {
  if (Find-ButtonRegex $script:Patterns.Cancel) {
    Stop-ConnectingAttempt | Out-Null
  }

  $connected = Test-Connected
  if ($connected) {
    $disconnect = Find-ButtonRegex $script:Patterns.Disconnect
    if (-not $disconnect) { throw "The Disconnect button was not found." }
    if (-not (Invoke-Climb $disconnect)) { throw "Could not press Disconnect." }
    Add-Step "disconnect requested"

    if (-not (Wait-For { Find-ButtonRegex $script:Patterns.Connect } 25 "Connect button after Disconnect")) {
      throw "X-VPN did not reach the disconnected state."
    }
    Add-Step "disconnected"
  } else {
    Add-Step "already disconnected"
  }

  $connect = Find-ButtonRegex $script:Patterns.Connect
  if (-not $connect) {
    $connect = Wait-For { Find-ButtonRegex $script:Patterns.Connect } 10 "Connect button"
  }
  if (-not $connect) { throw "The Connect button was not found." }
  if (-not (Invoke-Climb $connect)) { throw "Could not press Connect." }
  Add-Step "connect requested"

  $result = Wait-Connected ([Math]::Max(20, $TimeoutSec))
  if ($result -eq "timeout" -and -not $NoRetry) {
    Add-Step "connect retry"
    $connect = Find-ButtonRegex $script:Patterns.Connect
    if ($connect) {
      Invoke-Climb $connect | Out-Null
      $result = Wait-Connected 25
    }
  }
  if ($result -eq "error") { throw "X-VPN reported a connection error." }
  if ($result -ne "connected") { throw "X-VPN did not connect in time." }

  $finalProtocol = Get-ProtocolText
  if ($finalProtocol -and $finalProtocol -ne $Protocol) {
    throw "Connected, but X-VPN reports $finalProtocol instead of $Protocol."
  }
  Add-Step "connected: $Protocol"
}

try {
  $package = Get-XvpnPackage
  $script:installed = [bool]$package
  $script:running = [bool](Get-Process -Name "xvpn" -ErrorAction SilentlyContinue | Select-Object -First 1)

  $window = Get-XvpnWindow
  if (-not $window) {
    if ($Action -eq "Status") {
      # Status is a passive probe: never launch X-VPN just to render a badge.
      Write-Result ([pscustomobject]@{
        ok = $true
        connected = $false
        protocol = $null
        changed = $false
        started = $false
        hidden = $false
        error = $null
      })
      exit 0
    }
    # A live xvpn.exe without a readable CoreWindow is the dead-WebView state;
    # activation wakes the suspended instance and rebuilds its window.
    $script:started = $true
    $window = Start-Xvpn
    $script:installed = $true
    $script:running = $true
  }
  $script:window = $window
  $script:running = $true

  if ($Action -eq "Restart") {
    Show-XvpnWindow $window
  }

  Set-UiRoot $window
  $readySeconds = 15
  if ($Action -eq "Status") { $readySeconds = 2 }
  $ready = Wait-UiReady $readySeconds

  if (-not $ready -and $Action -eq "Restart") {
    # A previous run can leave xvpn.exe alive with a dead WebView: the UWP app
    # was suspended during a hide, the renderer crashed, or a cold start never
    # finished. Killing the process and launching once more recovers it.
    Stop-XvpnProcess
    $script:started = $true
    $window = Start-Xvpn
    $script:window = $window
    Show-XvpnWindow $window
    Set-UiRoot $window
    $ready = Wait-UiReady 40
  }

  if (-not $ready) {
    if ($Action -eq "Status") {
      # Passive probe: report the process as running without touching it.
      Write-Result ([pscustomobject]@{
        ok = $true
        connected = $false
        protocol = $null
        changed = $false
        started = $script:started
        hidden = $false
        error = $null
      })
      exit 0
    }
    Stop-WithError "The X-VPN window did not become responsive."
  }

  if ($Action -eq "Status") {
    $connected = Test-Connected
    $protocol = Get-ProtocolText
    Write-Result ([pscustomobject]@{
      ok = $true
      connected = $connected
      protocol = $protocol
      changed = $false
      started = $script:started
      hidden = $false
      error = $null
    })
    exit 0
  }

  $changed = $false
  $attempt = 0
  while ($true) {
    $attempt++
    try {
      Clear-TransientState
      if ($LocationName) { Select-Location $LocationName }
      $changed = Select-Protocol
      Restart-Connection
      break
    } catch {
      if ($NoRetry -or $attempt -ge 2) { throw }
      Add-Step "sequence failed, restarting X-VPN: $($_.Exception.Message)"
      Stop-XvpnProcess
      $script:started = $true
      $window = Start-Xvpn
      $script:window = $window
      Show-XvpnWindow $window
      Set-UiRoot $window
      if (-not (Wait-UiReady 40)) {
        Stop-WithError "The X-VPN window did not become responsive after restart."
      }
    }
  }

  $hidden = $false
  if (-not $KeepOpen) {
    $hidden = Hide-XvpnWindow $window
  }

  Write-Result ([pscustomobject]@{
    ok = $true
    connected = $true
    protocol = $Protocol
    changed = $changed
    started = $script:started
    hidden = $hidden
    error = $null
  })
  exit 0
} catch {
  Stop-WithError $_.Exception.Message
}
