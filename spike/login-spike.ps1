# Binh Dan Manager - v2 spike: can we type into the Riot Client login screen?
# (ASCII-only file on purpose: Windows PowerShell 5.1 mis-reads UTF-8.)
#
# Before running:
#   1. Open Riot Client and SIGN OUT so the login screen (username / password) is showing.
#   2. Do not touch keyboard or mouse for ~5 seconds after starting the script.
#
# Run:
#   Unblock-File .\login-spike.ps1
#   Set-ExecutionPolicy -Scope Process Bypass
#   .\login-spike.ps1
#
# It types a FAKE username and a FAKE password and does NOT press Enter,
# so no real login attempt is made. Clear the fields yourself afterwards.

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Win {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
}
"@

# --- 1. where is Riot Client installed? ---
$installs = 'C:\ProgramData\Riot Games\RiotClientInstalls.json'
if (Test-Path $installs) {
  $j = Get-Content $installs -Raw | ConvertFrom-Json
  Write-Host "RiotClientServices: $($j.rc_default)"
} else {
  Write-Host "RiotClientInstalls.json not found at $installs"
}

# --- 2. find the Riot Client window ---
$candidates = Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and ($_.ProcessName -like 'Riot*' -or $_.MainWindowTitle -like 'Riot*') }
Write-Host "Windows found:"
$candidates | ForEach-Object { Write-Host ("  process='{0}'  title='{1}'" -f $_.ProcessName, $_.MainWindowTitle) }
$win = $candidates | Select-Object -First 1
if (-not $win) { throw "No Riot Client window found. Open Riot Client on the login screen first." }

# --- 3. bring it to front ---
[Win]::ShowWindow($win.MainWindowHandle, 9) | Out-Null   # SW_RESTORE
Start-Sleep -Milliseconds 300
$ok = [Win]::SetForegroundWindow($win.MainWindowHandle)
Start-Sleep -Milliseconds 700
$front = ([Win]::GetForegroundWindow() -eq $win.MainWindowHandle)
Write-Host "SetForegroundWindow returned: $ok ; Riot window is in front: $front"

# --- 4. type fake credentials (no Enter) ---
[System.Windows.Forms.SendKeys]::SendWait('spike_user_123')
Start-Sleep -Milliseconds 200
[System.Windows.Forms.SendKeys]::SendWait('{TAB}')
Start-Sleep -Milliseconds 200
[System.Windows.Forms.SendKeys]::SendWait('spike_pass_456')
Write-Host ""
Write-Host "Done. Look at the Riot Client window:"
Write-Host "  - Is 'spike_user_123' in the USERNAME box?"
Write-Host "  - Is the PASSWORD box filled (dots)?"
Write-Host "Then clear both boxes. Nothing was submitted."
