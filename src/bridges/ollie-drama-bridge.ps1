#requires -Version 5.1
<#
  NoDramaVPN bridge for olliEcode.

  NoDramaVPN runs with administrator rights (it relaunches itself through the
  "NoDramaVPNRunner" scheduled task), so a normal process cannot read its UI
  Automation tree. This bridge runs elevated, talks to olliEcode over a local
  TCP socket, and drives the app through UI Automation:

    * makes sure the app is running and the window is visible
    * makes sure the protocol is Shadow
    * makes sure the location is Auto
    * connects / disconnects and verifies the result

  Modes:
    Setup     - one-time elevated install: token + scheduled task + server
    Serve     - run the TCP server (normally started by the scheduled task)
    Status    - one-shot status
    Connect   - one-shot connect
    Disconnect- one-shot disconnect
    Stop      - stop the TCP server

  The TCP server listens on 127.0.0.1 only and requires the token stored in
  %LOCALAPPDATA%\ollie-shield\drama.token.
#>
param(
  [Parameter(Mandatory = $true)]
  [ValidateSet("Setup", "Serve", "Status", "Connect", "Disconnect", "Stop", "Ping")]
  [string]$Action,
  [string]$Token = ""
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$ScriptPath = $MyInvocation.MyCommand.Path
$AppExe = "C:\Program Files (x86)\NoDramaVPN\NoDramaVPN.exe"
$TaskName = "OllieEcodeDramaBridge"
$Port = 47658
$StateDir = Join-Path $env:LOCALAPPDATA "ollie-shield"
$TokenFile = Join-Path $StateDir "drama.token"
$LogFile = Join-Path $StateDir "drama-bridge.log"
$ConnectStateFile = Join-Path $StateDir "drama-state.json"
$SettingsGlob = Join-Path $env:LOCALAPPDATA "NoDramaVPN\NoDramaVPN.exe_Url_*\*\user.config"
$Script:Steps = New-Object System.Collections.Generic.List[string]

function Write-Log([string]$Message) {
  try {
    if (-not (Test-Path $StateDir)) { New-Item -ItemType Directory -Path $StateDir -Force | Out-Null }
    if (Test-Path $LogFile) {
      $info = Get-Item $LogFile -ErrorAction SilentlyContinue
      if ($info -and $info.Length -gt 1048576) { Remove-Item $LogFile -Force -ErrorAction SilentlyContinue }
    }
    $line = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss") + " [" + $PID + "] " + $Message
    Add-Content -Path $LogFile -Value $line -Encoding UTF8 -ErrorAction SilentlyContinue
  } catch { }
}

function Add-Step([string]$Message) {
  $Script:Steps.Add($Message)
  Write-Log $Message
}

function Write-Json($Object) {
  $json = $Object | ConvertTo-Json -Compress -Depth 8
  [Console]::Out.WriteLine($json)
  [Console]::Out.Flush()
}

function Get-ConfigSettings {
  $result = @{}
  try {
    $file = Get-ChildItem $SettingsGlob -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (-not $file) { return $result }
    [xml]$xml = Get-Content $file.FullName -ErrorAction Stop
    $group = $xml.configuration.userSettings.'NoDramaVPN.Properties.Settings'
    if (-not $group) { return $result }
    foreach ($setting in $group.setting) {
      if ($setting.name) { $result[[string]$setting.name] = [string]$setting.value }
    }
  } catch { }
  return $result
}

# ---------------------------------------------------------------------------
# UI Automation helpers
# ---------------------------------------------------------------------------

Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class OllieDramaNative {
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, UIntPtr e);
  public static void Click(int x, int y) {
    SetCursorPos(x, y);
    System.Threading.Thread.Sleep(90);
    mouse_event(2, 0, 0, 0, UIntPtr.Zero);
    System.Threading.Thread.Sleep(60);
    mouse_event(4, 0, 0, 0, UIntPtr.Zero);
  }
}
"@

[OllieDramaNative]::SetProcessDPIAware() | Out-Null
$AE = [System.Windows.Automation.AutomationElement]
$InvokePattern = [System.Windows.Automation.InvokePattern]::Pattern
$SelectionItemPattern = [System.Windows.Automation.SelectionItemPattern]::Pattern
$ExpandCollapsePattern = [System.Windows.Automation.ExpandCollapsePattern]::Pattern

function Get-AppProcess {
  return Get-Process NoDramaVPN -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
}

function Get-AppRoot {
  $proc = Get-AppProcess
  if (-not $proc) { return $null }
  try { return $AE::FromHandle([IntPtr]$proc.MainWindowHandle) } catch { return $null }
}

function Find-Id($Root, [string]$Id) {
  if (-not $Root) { return $null }
  try {
    $cond = New-Object System.Windows.Automation.PropertyCondition($AE::AutomationIdProperty, $Id)
    return $Root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
  } catch { return $null }
}

function Test-Visible($Element) {
  if (-not $Element) { return $false }
  try { return (-not $Element.Current.IsOffscreen) } catch { return $false }
}

function Wait-Id($Root, [string]$Id, [int]$Seconds) {
  $deadline = (Get-Date).AddSeconds($Seconds)
  while ((Get-Date) -lt $deadline) {
    $el = Find-Id $Root $Id
    if ($el) { return $el }
    Start-Sleep -Milliseconds 350
  }
  return $null
}

function Test-HasPattern($Element, $Pattern) {
  if (-not $Element) { return $false }
  try {
    $obj = $null
    return [bool]$Element.TryGetCurrentPattern($Pattern, [ref]$obj)
  } catch { return $false }
}

# Items inside a WPF dropdown live in a separate popup window, so they are not
# descendants of the main window element. Search the whole desktop for the
# process id instead, and only accept the instance that supports the wanted
# pattern (the main window tree also exposes pattern-less duplicates).
function Wait-ProcessItem([string]$Id, [int]$Seconds, [bool]$RequireSelect, [bool]$OnScreenOnly) {
  $deadline = (Get-Date).AddSeconds($Seconds)
  while ((Get-Date) -lt $deadline) {
    $proc = Get-AppProcess
    if (-not $proc) { return $null }
    try {
      $byPid = New-Object System.Windows.Automation.PropertyCondition($AE::ProcessIdProperty, [int]$proc.Id)
      $byId = New-Object System.Windows.Automation.PropertyCondition($AE::AutomationIdProperty, $Id)
      $all = $AE::RootElement.FindAll([System.Windows.Automation.TreeScope]::Descendants, (New-Object System.Windows.Automation.AndCondition($byPid, $byId)))
      foreach ($item in $all) {
        if ($RequireSelect -and -not (Test-HasPattern $item $SelectionItemPattern)) { continue }
        if ($OnScreenOnly) {
          try {
            $rect = $item.Current.BoundingRectangle
            if ($rect.Width -le 0 -or $rect.X -lt -1000 -or $item.Current.IsOffscreen) { continue }
          } catch { continue }
        }
        return $item
      }
    } catch { }
    Start-Sleep -Milliseconds 300
  }
  return $null
}

function Invoke-Element($Element) {
  if (-not $Element) { throw "UI element not found" }
  $pattern = $Element.GetCurrentPattern($InvokePattern)
  $pattern.Invoke()
}

function Select-Item($Element) {
  if (-not $Element) { throw "UI item not found" }
  $pattern = $Element.GetCurrentPattern($SelectionItemPattern)
  $pattern.Select()
}

function Test-Selected($Element) {
  if (-not $Element) { return $false }
  try { return [bool]($Element.GetCurrentPattern($SelectionItemPattern).Current.IsSelected) } catch { return $false }
}

function Focus-App {
  $proc = Get-AppProcess
  if (-not $proc) { return $false }
  $h = [IntPtr]$proc.MainWindowHandle
  try {
    if ([OllieDramaNative]::IsIconic($h)) {
      [OllieDramaNative]::ShowWindow($h, 9) | Out-Null
      Start-Sleep -Milliseconds 500
    }
    [OllieDramaNative]::SetForegroundWindow($h) | Out-Null
    Start-Sleep -Milliseconds 250
    return ([OllieDramaNative]::GetForegroundWindow() -eq $h)
  } catch { return $false }
}

function Ensure-Foreground {
  if (Focus-App) { return $true }
  Start-Sleep -Milliseconds 500
  return (Focus-App)
}

function Ensure-AppWindow {
  $proc = Get-AppProcess
  if (-not $proc) {
    if (-not (Test-Path $AppExe)) { throw "NoDramaVPN is not installed" }
    Add-Step "starting NoDramaVPN"
    Start-Process -FilePath $AppExe -WorkingDirectory (Split-Path $AppExe) | Out-Null
    $deadline = (Get-Date).AddSeconds(35)
    while ((Get-Date) -lt $deadline) {
      Start-Sleep -Milliseconds 500
      $proc = Get-AppProcess
      if ($proc) { break }
    }
  }
  if (-not $proc) { throw "NoDramaVPN did not open its window" }
  Focus-App | Out-Null
  Start-Sleep -Milliseconds 700
  $root = Get-AppRoot
  if (-not $root) { throw "NoDramaVPN window is not readable" }
  # The main screen shows Connect, Disconnect or (after a failed attempt) an
  # Error/retry button. Any of them means the UI has finished loading.
  $deadline = (Get-Date).AddSeconds(30)
  $ready = $false
  while ((Get-Date) -lt $deadline) {
    foreach ($id in @("ConnectButton", "DisconnectButton", "ErrorButton")) {
      if (Find-Id $root $id) { $ready = $true; break }
    }
    if ($ready) { break }
    Start-Sleep -Milliseconds 350
  }
  if (-not $ready) { throw "NoDramaVPN UI did not finish loading" }
  return $root
}

function Ensure-Home($Root) {
  $homeButton = Find-Id $Root "HomeButton"
  if ($homeButton) {
    try { Invoke-Element $homeButton } catch { }
    Start-Sleep -Milliseconds 800
  }
}

function Get-ConnectionState($Root) {
  $connected = Test-Visible (Find-Id $Root "DisconnectButton")
  $connecting = Test-Visible (Find-Id $Root "ConnectingButton")
  $failed = Test-Visible (Find-Id $Root "ErrorButton")
  return [pscustomobject]@{ Connected = $connected; Connecting = $connecting; Failed = $failed }
}

function Get-LocationName($Root) {
  $node = Find-Id $Root "ServerNameText"
  if (-not $node) { return $null }
  try { return [string]$node.Current.Name } catch { return $null }
}

# NoDramaVPN works well with either Shadow or OpenVPN TCP. Both are accepted
# for the connection and the helper can switch between them on a retry.
function Get-ProtocolKey([string]$Value) {
  $v = ([string]$Value).Trim()
  if ($v -match '^(?i)shadow$') { return "Shadow" }
  if ($v -match '^(?i)open\s*vpn\s*tcp$' -or $v -match '^(?i)openvpntcp$') { return "OpenVpnTcp" }
  return $null
}

function Get-ProtocolLabel([string]$Value) {
  $key = Get-ProtocolKey $Value
  if ($key -eq "Shadow") { return "Shadow" }
  if ($key -eq "OpenVpnTcp") { return "OpenVPN TCP" }
  if ($Value) { return [string]$Value }
  return "?"
}

function Test-AllowedProtocol([string]$Value) {
  return [bool](Get-ProtocolKey $Value)
}

function Wait-ProtocolValue([string]$Expected, [int]$Seconds) {
  $deadline = (Get-Date).AddSeconds($Seconds)
  while ($true) {
    $values = Get-ConfigSettings
    $current = Get-ProtocolKey $values["protocol"]
    if ($current -eq $Expected) { return $true }
    if ((Get-Date) -ge $deadline) { return $false }
    Start-Sleep -Milliseconds 300
  }
}

function Set-ProtocolAllowed($Root, [ref]$Changed, [string]$Target = "Shadow") {
  $settings = Get-ConfigSettings
  $current = Get-ProtocolKey $settings["protocol"]
  if ($current) {
    Add-Step ("protocol already " + (Get-ProtocolLabel $current))
    return $current
  }
  if (-not (Ensure-Foreground)) { throw "Could not bring NoDramaVPN to the foreground" }
  $settingsButton = Find-Id $Root "SettingsButton"
  if (-not $settingsButton) { throw "Settings button not found" }
  Invoke-Element $settingsButton
  Start-Sleep -Milliseconds 1200
  $combo = Wait-Id $Root "ProtocolCombobox" 12
  if (-not $combo) { throw "Protocol selector not found" }
  $ecp = $combo.GetCurrentPattern($ExpandCollapsePattern)
  try { $ecp.Expand() } catch { }
  Start-Sleep -Milliseconds 700
  $itemId = if ($Target -eq "OpenVpnTcp") { "cmb_protocol_OpenVpnTcp" } else { "cmb_protocol_Shadow" }
  $label = Get-ProtocolLabel $Target
  $item = Wait-ProcessItem $itemId 8 $true $true
  if (-not $item) {
    try { $ecp.Collapse() } catch { }
    throw ("Protocol option not found: " + $label)
  }
  Add-Step ("selecting protocol " + $label)
  $selected = $false
  try {
    $item.GetCurrentPattern($SelectionItemPattern).Select()
    $selected = $true
  } catch {
    Write-Log ("protocol select error: " + $_.Exception.Message)
  }
  if ($selected) {
    $selected = Wait-ProtocolValue $Target 8
  } else {
    # Fallback: click the popup row like a user would.
    try {
      $rect = $item.Current.BoundingRectangle
      if ($rect.Width -gt 0 -and $rect.X -gt -1000) {
        [OllieDramaNative]::Click([int]($rect.X + $rect.Width / 2), [int]($rect.Y + $rect.Height / 2))
        $selected = Wait-ProtocolValue $Target 8
      }
    } catch { }
  }
  try { $ecp.Collapse() } catch { }
  Start-Sleep -Milliseconds 600
  Ensure-Home $Root
  if (-not $selected) { throw ("NoDramaVPN did not switch the protocol to " + $label) }
  $Changed.Value = $true
  Add-Step ("protocol set to " + $label)
  return $Target
}

function Set-LocationAuto($Root, [ref]$Changed) {
  $settings = Get-ConfigSettings
  $current = Get-LocationName $Root
  if ($settings["selected_server_id"] -eq "0" -and $current -and $current -match "^\s*Auto") {
    Add-Step "location already Auto"
    return "Auto"
  }
  $serverRow = Find-Id $Root "ServerNameText"
  if (-not $serverRow) { throw "Server row not found" }
  if (-not (Ensure-Foreground)) { throw "Could not bring NoDramaVPN to the foreground" }
  $rect = $serverRow.Current.BoundingRectangle
  if ($rect.Width -le 0 -or $rect.X -lt -1000) { throw "Server row is not visible" }
  Add-Step "opening the server list"
  # The row itself has no Invoke pattern: click its center like a user would.
  [OllieDramaNative]::Click([int]($rect.X + $rect.Width / 2), [int]($rect.Y + $rect.Height / 2))
  $list = Wait-Id $Root "AllServerListView" 12
  if (-not $list) { throw "Server list did not open" }
  Start-Sleep -Milliseconds 400
  # SelectionItemPattern.Select() on a server row only highlights it: the app
  # commits the choice on a real click, so click the Auto row.
  $auto = Wait-ProcessItem "server_0" 8 $false $true
  if (-not $auto) {
    Ensure-Home $Root
    throw "Auto location not found in the server list"
  }
  $autoRect = $auto.Current.BoundingRectangle
  if ($autoRect.Width -le 0) {
    Ensure-Home $Root
    throw "Auto location is not visible in the server list"
  }
  Add-Step "selecting location Auto"
  [OllieDramaNative]::Click([int]($autoRect.X + $autoRect.Width / 2), [int]($autoRect.Y + $autoRect.Height / 2))
  $deadline = (Get-Date).AddSeconds(12)
  $picked = $false
  while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 350
    $now = Get-ConfigSettings
    $stillList = Find-Id $Root "AllServerListView"
    if ($now["selected_server_id"] -eq "0" -and -not $stillList) { $picked = $true; break }
  }
  Start-Sleep -Milliseconds 500
  Ensure-Home $Root
  if (-not $picked) { throw "NoDramaVPN did not switch the location to Auto" }
  $Changed.Value = $true
  Add-Step "location set to Auto"
  return "Auto"
}

# Returns "connected", "failed" (the app shows its Error/retry button) or
# "timeout". A failed attempt is retried by clicking that Error button, exactly
# like a user would: NoDramaVPN uses it as "try again".
function Wait-ConnectedAttempt($Root, [int]$Seconds) {
  $deadline = (Get-Date).AddSeconds($Seconds)
  while ((Get-Date) -lt $deadline) {
    $state = Get-ConnectionState $Root
    if ($state.Connected) { return "connected" }
    if ($state.Failed) { return "failed" }
    Start-Sleep -Milliseconds 400
  }
  return "timeout"
}

function Wait-Disconnected($Root, [int]$Seconds) {
  $deadline = (Get-Date).AddSeconds($Seconds)
  while ((Get-Date) -lt $deadline) {
    $state = Get-ConnectionState $Root
    if (-not $state.Connected -and -not $state.Connecting) { return $true }
    Start-Sleep -Milliseconds 400
  }
  return $false
}

function Read-ConnectState {
  try {
    if (-not (Test-Path $ConnectStateFile)) { return $null }
    $data = Get-Content $ConnectStateFile -Raw -ErrorAction Stop | ConvertFrom-Json
    if (-not $data) { return $null }
    $at = 0
    try { $at = [long]$data.at } catch { $at = 0 }
    if ($at -le 0 -or ((([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()) - $at) -gt 86400000)) { return $null }
    return $data
  } catch { return $null }
}

function Save-ConnectState([string]$Protocol, [string]$Location, [string]$ServerId) {
  try {
    if (-not (Test-Path $StateDir)) { New-Item -ItemType Directory -Path $StateDir -Force | Out-Null }
    $data = [pscustomobject]@{
      protocol = $Protocol
      location = $Location
      serverId = $ServerId
      at = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
    }
    [System.IO.File]::WriteAllText($ConnectStateFile, ($data | ConvertTo-Json -Compress), (New-Object System.Text.UTF8Encoding($false)))
  } catch { }
}

function Clear-ConnectState {
  try { if (Test-Path $ConnectStateFile) { Remove-Item $ConnectStateFile -Force -ErrorAction SilentlyContinue } } catch { }
}

function Get-Snapshot([bool]$Deep) {
  $settings = Get-ConfigSettings
  $protocol = if ($settings["protocol"]) { [string]$settings["protocol"] } else { $null }
  $location = if ($settings["selected_server_id"] -eq "0") { "Auto" } else { $null }
  $proc = Get-AppProcess
  if (-not $proc) {
    return [pscustomobject]@{
      ok = $true
      action = "Status"
      installed = (Test-Path $AppExe)
      running = $false
      connected = $false
      connecting = $false
      protocol = $protocol
      location = $location
      serverName = $null
      changed = $false
      started = $false
      steps = @($Script:Steps)
      error = $null
    }
  }
  $root = Get-AppRoot
  if (-not $root) {
    return [pscustomobject]@{
      ok = $false
      action = "Status"
      installed = $true
      running = $true
      connected = $false
      connecting = $false
      protocol = $protocol
      location = $location
      serverName = $null
      changed = $false
      started = $false
      steps = @($Script:Steps)
      error = "NoDramaVPN window is not readable"
    }
  }
  $state = Get-ConnectionState $root
  $serverName = Get-LocationName $root
  if (-not $location -and $serverName -and $serverName -match "^\s*Auto") { $location = "Auto" }
  if ($state.Connected) {
    # While a connection is up NoDramaVPN stores the concrete server id that
    # Auto picked; remember the Auto choice only while that same server is up.
    $saved = Read-ConnectState
    if ($saved -and [string]$saved.serverId -eq [string]$settings["selected_server_id"]) {
      if (-not $location -and $saved.location) { $location = [string]$saved.location }
      if (-not $protocol -and $saved.protocol) { $protocol = [string]$saved.protocol }
    }
  }
  return [pscustomobject]@{
    ok = $true
    action = "Status"
    installed = $true
    running = $true
    connected = [bool]$state.Connected
    connecting = [bool]$state.Connecting
    protocol = $protocol
    location = $location
    serverName = $serverName
    changed = $false
    started = $false
    steps = @($Script:Steps)
    error = $null
  }
}

function Invoke-Connect {
  $Script:Steps.Clear()
  $changed = $false
  $started = $false
  $verified = $false
  try {
    $hadWindow = [bool](Get-AppProcess)
    $root = Ensure-AppWindow
    if (-not $hadWindow) { $started = $true }
    Ensure-Home $root
    $state = Get-ConnectionState $root
    $settings = Get-ConfigSettings
    $saved = Read-ConnectState
    $protocolOk = Test-AllowedProtocol $settings["protocol"]
    $savedProtocolOk = [bool]($saved -and (Test-AllowedProtocol ([string]$saved.protocol)))
    $locationOk = [bool](
      $saved -and
      $saved.location -eq "Auto" -and
      $savedProtocolOk -and
      [string]$saved.serverId -eq [string]$settings["selected_server_id"]
    )
    if ($state.Connected -and $protocolOk -and $locationOk) {
      Add-Step ("already connected (" + (Get-ProtocolLabel $settings["protocol"]) + ", Auto)")
    } else {
      if ($state.Connected -or $state.Connecting) {
        # Already connected, but not with the verified Shadow + Auto pair:
        # drop the tunnel first, then apply the required settings.
        Add-Step "reconfiguring connection"
        if ($state.Connected) {
          $dropButton = Find-Id $root "DisconnectButton"
        } else {
          $dropButton = Find-Id $root "ConnectingButton"
        }
        if (-not $dropButton) { throw "Disconnect button not found" }
        Invoke-Element $dropButton
        if (-not (Wait-Disconnected $root 45)) { throw "NoDramaVPN did not disconnect in time" }
        Add-Step "disconnected"
        $changed = $true
        Ensure-Home $root
      }
      Set-ProtocolAllowed $root ([ref]$changed) "Shadow" | Out-Null
      Set-LocationAuto $root ([ref]$changed) | Out-Null
      $verified = $true
      Ensure-Home $root
      $maxAttempts = 3
      $outcome = "failed"
      for ($attempt = 1; $attempt -le $maxAttempts; $attempt++) {
        $state = Get-ConnectionState $root
        if ($state.Connected) { $outcome = "connected"; break }
        if ($attempt -gt 1) {
          # A failed attempt may be the protocol: try the other allowed one
          # (Shadow <-> OpenVPN TCP) before clicking retry again.
          $attemptSettings = Get-ConfigSettings
          $currentKey = Get-ProtocolKey $attemptSettings["protocol"]
          $nextKey = if ($currentKey -eq "Shadow") { "OpenVpnTcp" } else { "Shadow" }
          if ($currentKey -ne $nextKey) {
            Add-Step ("switching protocol to " + (Get-ProtocolLabel $nextKey))
            try {
              Set-ProtocolAllowed $root ([ref]$changed) $nextKey | Out-Null
            } catch {
              Write-Log ("protocol switch before retry failed: " + $_.Exception.Message)
            }
            Ensure-Home $root
          }
        }
        $state = Get-ConnectionState $root
        if ($state.Connected) { $outcome = "connected"; break }
        if ($state.Failed) {
          # The app is sitting on its error screen: its Error button is the
          # retry button, so use it for the next attempt.
          $buttonId = "ErrorButton"
        } else {
          $buttonId = "ConnectButton"
        }
        if ($attempt -eq 1) {
          Add-Step "connecting"
        } else {
          $retrySettings = Get-ConfigSettings
          $retryLabel = Get-ProtocolLabel $retrySettings["protocol"]
          Add-Step ("retrying connection (" + ($attempt - 1) + "/" + ($maxAttempts - 1) + ") with " + $retryLabel)
        }
        $button = Find-Id $root $buttonId
        if (-not $button) { throw "Connect button not found" }
        Invoke-Element $button
        Start-Sleep -Milliseconds 900
        $outcome = Wait-ConnectedAttempt $root 80
        if ($outcome -eq "connected") {
          Add-Step "connected"
          $changed = $true
          break
        }
        if ($outcome -eq "timeout") { break }
      }
      if ($outcome -eq "failed") { throw "NoDramaVPN reported a connection error" }
      if ($outcome -ne "connected") { throw "NoDramaVPN did not connect in time" }
    }
    if ($verified) {
      $nowSettings = Get-ConfigSettings
      $nowKey = Get-ProtocolKey $nowSettings["protocol"]
      if (-not $nowKey) { $nowKey = "Shadow" }
      Save-ConnectState $nowKey "Auto" ([string]$nowSettings["selected_server_id"])
    }
    Focus-App | Out-Null
    $snapshot = Get-Snapshot $false
    return [pscustomobject]@{
      ok = $true
      action = "Connect"
      installed = $true
      running = $true
      connected = $true
      connecting = $false
      protocol = $snapshot.protocol
      location = $snapshot.location
      serverName = $snapshot.serverName
      changed = $changed
      started = $started
      steps = @($Script:Steps)
      error = $null
    }
  } catch {
    $snapshot = $null
    try { $snapshot = Get-Snapshot $false } catch { }
    return [pscustomobject]@{
      ok = $false
      action = "Connect"
      installed = (Test-Path $AppExe)
      running = [bool](Get-AppProcess)
      connected = [bool]($snapshot -and $snapshot.connected)
      connecting = [bool]($snapshot -and $snapshot.connecting)
      protocol = if ($snapshot) { $snapshot.protocol } else { $null }
      location = if ($snapshot) { $snapshot.location } else { $null }
      serverName = if ($snapshot) { $snapshot.serverName } else { $null }
      changed = $changed
      started = $started
      steps = @($Script:Steps)
      error = $_.Exception.Message
    }
  }
}

function Invoke-Disconnect {
  $Script:Steps.Clear()
  $changed = $false
  try {
    $root = Ensure-AppWindow
    Ensure-Home $root
    $state = Get-ConnectionState $root
    if (-not $state.Connected -and -not $state.Connecting) {
      Add-Step "already disconnected"
    } else {
      if ($state.Connected) {
        $button = Find-Id $root "DisconnectButton"
      } else {
        $button = Find-Id $root "ConnectingButton"
      }
      if (-not $button) { throw "Disconnect button not found" }
      Add-Step "disconnecting"
      Invoke-Element $button
      if (-not (Wait-Disconnected $root 45)) { throw "NoDramaVPN did not disconnect in time" }
      Add-Step "disconnected"
      $changed = $true
    }
    Clear-ConnectState
    $snapshot = Get-Snapshot $false
    return [pscustomobject]@{
      ok = $true
      action = "Disconnect"
      installed = $true
      running = $true
      connected = $false
      connecting = $false
      protocol = $snapshot.protocol
      location = $snapshot.location
      serverName = $snapshot.serverName
      changed = $changed
      started = $false
      steps = @($Script:Steps)
      error = $null
    }
  } catch {
    $snapshot = $null
    try { $snapshot = Get-Snapshot $false } catch { }
    return [pscustomobject]@{
      ok = $false
      action = "Disconnect"
      installed = (Test-Path $AppExe)
      running = [bool](Get-AppProcess)
      connected = [bool]($snapshot -and $snapshot.connected)
      connecting = [bool]($snapshot -and $snapshot.connecting)
      protocol = if ($snapshot) { $snapshot.protocol } else { $null }
      location = if ($snapshot) { $snapshot.location } else { $null }
      serverName = if ($snapshot) { $snapshot.serverName } else { $null }
      changed = $changed
      started = $false
      steps = @($Script:Steps)
      error = $_.Exception.Message
    }
  }
}

# ---------------------------------------------------------------------------
# Token + TCP server
# ---------------------------------------------------------------------------

function Ensure-Token {
  if (-not (Test-Path $StateDir)) { New-Item -ItemType Directory -Path $StateDir -Force | Out-Null }
  if (-not (Test-Path $TokenFile)) {
    $bytes = New-Object byte[] 32
    $rng = [System.Security.Cryptography.RandomNumberGenerator]::Create()
    $rng.GetBytes($bytes)
    $value = ($bytes | ForEach-Object { $_.ToString("x2") }) -join ""
    [System.IO.File]::WriteAllText($TokenFile, $value)
    try { (Get-Item $TokenFile).Attributes = "Hidden" } catch { }
  }
  return (Get-Content $TokenFile -Raw).Trim()
}

function Test-Token([string]$Given) {
  try {
    $expected = (Get-Content $TokenFile -Raw).Trim()
    if (-not $expected) { return $false }
    return [string]::Equals($expected, [string]$Given, [System.StringComparison]::Ordinal)
  } catch { return $false }
}

function Start-Server {
  $token = Ensure-Token
  $listener = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Loopback, $Port)
  $listener.Start()
  Write-Log "server listening on 127.0.0.1:$Port"
  $lastRequest = Get-Date
  while ($true) {
    if (-not $listener.Pending()) {
      Start-Sleep -Milliseconds 150
      if (((Get-Date) - $lastRequest).TotalMinutes -gt 45) {
        Write-Log "server idle timeout"
        break
      }
      continue
    }
    $client = $listener.AcceptTcpClient()
    $client.ReceiveTimeout = 15000
    $client.SendTimeout = 15000
    $stop = $false
    try {
      $stream = $client.GetStream()
      $reader = New-Object System.IO.StreamReader($stream, [System.Text.Encoding]::UTF8)
      $writer = New-Object System.IO.StreamWriter($stream, (New-Object System.Text.UTF8Encoding($false)))
      $writer.AutoFlush = $true
      $line = $reader.ReadLine()
      if ($line) {
        $payload = $null
        try { $payload = $line | ConvertFrom-Json } catch { }
        if (-not $payload) {
          $writer.WriteLine((@{ ok = $false; error = "bad request" } | ConvertTo-Json -Compress))
        } elseif (-not (Test-Token ([string]$payload.token))) {
          $writer.WriteLine((@{ ok = $false; error = "unauthorized" } | ConvertTo-Json -Compress))
        } else {
          $requestAction = [string]$payload.action
          Write-Log "request $requestAction"
          $result = $null
          switch ($requestAction) {
            "ping" { $result = [pscustomobject]@{ ok = $true; pong = $true; pid = $PID } }
            "status" { $result = Get-Snapshot $false }
            "connect" { $result = Invoke-Connect }
            "disconnect" { $result = Invoke-Disconnect }
            "stop" { $result = [pscustomobject]@{ ok = $true; stopping = $true }; $stop = $true }
            default { $result = [pscustomobject]@{ ok = $false; error = "unknown action" } }
          }
          $writer.WriteLine(($result | ConvertTo-Json -Compress -Depth 8))
        }
      }
      $lastRequest = Get-Date
    } catch {
      Write-Log ("client error: " + $_.Exception.Message)
    } finally {
      try { $client.Close() } catch { }
    }
    if ($stop) { break }
  }
  try { $listener.Stop() } catch { }
  Write-Log "server stopped"
}

function Register-BridgeTask {
  $ps = Join-Path $env:SystemRoot "System32\WindowsPowerShell\v1.0\powershell.exe"
  $argument = '-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File "' + $ScriptPath + '" -Action Serve'
  $action = New-ScheduledTaskAction -Execute $ps -Argument $argument -WorkingDirectory (Split-Path $ScriptPath)
  $principal = New-ScheduledTaskPrincipal -UserId ($env:USERDOMAIN + "\" + $env:USERNAME) -LogonType Interactive -RunLevel Highest
  $settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew -StartWhenAvailable
  Register-ScheduledTask -TaskName $TaskName -Action $action -Principal $principal -Settings $settings -Force | Out-Null
  Write-Log "scheduled task registered"
}

function Test-Bridge([int]$TimeoutMs = 1200) {
  try {
    $client = New-Object System.Net.Sockets.TcpClient
    $iar = $client.BeginConnect("127.0.0.1", $Port, $null, $null)
    if (-not $iar.AsyncWaitHandle.WaitOne($TimeoutMs)) { $client.Close(); return $false }
    $client.EndConnect($iar)
    $stream = $client.GetStream()
    $stream.ReadTimeout = $TimeoutMs
    $writer = New-Object System.IO.StreamWriter($stream, (New-Object System.Text.UTF8Encoding($false)))
    $writer.AutoFlush = $true
    $token = Ensure-Token
    $writer.WriteLine((@{ action = "ping"; token = $token } | ConvertTo-Json -Compress))
    $reader = New-Object System.IO.StreamReader($stream, [System.Text.Encoding]::UTF8)
    $line = $reader.ReadLine()
    $client.Close()
    if (-not $line) { return $false }
    $data = $line | ConvertFrom-Json
    return [bool]$data.ok
  } catch { return $false }
}

function Start-BridgeProcess {
  $ps = Join-Path $env:SystemRoot "System32\WindowsPowerShell\v1.0\powershell.exe"
  $argument = '-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File "' + $ScriptPath + '" -Action Serve'
  Start-Process -FilePath $ps -ArgumentList $argument -WindowStyle Hidden -WorkingDirectory (Split-Path $ScriptPath) | Out-Null
  $deadline = (Get-Date).AddSeconds(20)
  while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 400
    if (Test-Bridge 800) { return $true }
  }
  return $false
}

function Invoke-Setup {
  Ensure-Token | Out-Null
  $taskOk = $true
  try { Register-BridgeTask } catch { $taskOk = $false; Write-Log ("task error: " + $_.Exception.Message) }
  $serverOk = $false
  if (Test-Bridge 800) {
    $serverOk = $true
  } else {
    $serverOk = Start-BridgeProcess
  }
  if (-not $serverOk) {
    # Last resort: run the server in this elevated process, detached from the
    # caller by starting a new hidden process (already elevated).
    $serverOk = Start-BridgeProcess
  }
  return [pscustomobject]@{
    ok = $serverOk
    action = "Setup"
    task = $taskOk
    server = $serverOk
    tokenFile = $TokenFile
    taskName = $TaskName
    error = if ($serverOk) { $null } else { "Could not start the elevated bridge" }
  }
}

# ---------------------------------------------------------------------------
# Entry point
# ---------------------------------------------------------------------------

try {
  switch ($Action) {
    "Ping" {
      Write-Json ([pscustomobject]@{ ok = $true; pong = $true; pid = $PID })
      exit 0
    }
    "Setup" {
      $result = Invoke-Setup
      Write-Json $result
      if ($result.ok) { exit 0 } else { exit 1 }
    }
    "Serve" {
      Start-Server
      exit 0
    }
    "Status" {
      Write-Json (Get-Snapshot $true)
      exit 0
    }
    "Connect" {
      $result = Invoke-Connect
      Write-Json $result
      if ($result.ok) { exit 0 } else { exit 1 }
    }
    "Disconnect" {
      $result = Invoke-Disconnect
      Write-Json $result
      if ($result.ok) { exit 0 } else { exit 1 }
    }
    "Stop" {
      if (-not (Test-Token $Token)) { Write-Json ([pscustomobject]@{ ok = $false; error = "unauthorized" }); exit 1 }
      try {
        $client = New-Object System.Net.Sockets.TcpClient("127.0.0.1", $Port)
        $stream = $client.GetStream()
        $writer = New-Object System.IO.StreamWriter($stream, (New-Object System.Text.UTF8Encoding($false)))
        $writer.AutoFlush = $true
        $writer.WriteLine((@{ action = "stop"; token = $Token } | ConvertTo-Json -Compress))
        $reader = New-Object System.IO.StreamReader($stream, [System.Text.Encoding]::UTF8)
        $line = $reader.ReadLine()
        $client.Close()
        [Console]::Out.WriteLine($line)
      } catch {
        Write-Json ([pscustomobject]@{ ok = $false; error = $_.Exception.Message })
        exit 1
      }
      exit 0
    }
  }
} catch {
  Write-Log ("fatal: " + $_.Exception.Message)
  Write-Json ([pscustomobject]@{ ok = $false; action = $Action; error = $_.Exception.Message; steps = @($Script:Steps) })
  exit 1
}
