# Binh Dan Manager - v2 spike: switch Riot accounts by swapping the saved session file.
# ASCII-only on purpose (Windows PowerShell 5.1).
#
# The session file holds your "Stay signed in" login. Treat the copies in .\spike-sessions\
# like passwords: do NOT send them to anyone, and delete the folder when the test is over.
#
#   .\session-spike.ps1 -Mode files                # show what is in Riot Client\Data
#   .\session-spike.ps1 -Mode capture -Name A      # close Riot Client, save current session as "A"
#   .\session-spike.ps1 -Mode switch  -Name A      # close Riot Client, put session "A" back, reopen
#   .\session-spike.ps1 -Mode logout               # close Riot Client, remove session, reopen (login screen?)
#   .\session-spike.ps1 -Mode list                 # saved sessions
#
# v2: switch/logout first save the live session back to the active account.

param(
  [ValidateSet('files','capture','switch','logout','list')] [string]$Mode = 'files',
  [string]$Name
)
$ErrorActionPreference = 'Stop'

$dataDir  = Join-Path $env:LOCALAPPDATA 'Riot Games\Riot Client\Data'
$session  = Join-Path $dataDir 'RiotGamesPrivateSettings.yaml'
$store    = Join-Path $PSScriptRoot 'spike-sessions'
$installs = 'C:\ProgramData\Riot Games\RiotClientInstalls.json'
New-Item -ItemType Directory -Force -Path $store | Out-Null

function Assert-NoGame {
  $games = Get-Process -ErrorAction SilentlyContinue | Where-Object {
    $_.ProcessName -like 'VALORANT*' -or $_.ProcessName -like 'League*'
  }
  if ($games) { throw "A game is running ($($games.ProcessName -join ', ')). Close it first." }
}

function Stop-Riot {
  $names = 'Riot Client','RiotClientServices','RiotClientUx','RiotClientUxRender','RiotClientCrashHandler'
  foreach ($n in $names) { Get-Process -Name $n -ErrorAction SilentlyContinue | Stop-Process -Force }
  for ($i = 0; $i -lt 20; $i++) {
    $left = Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like 'RiotClient*' -or $_.ProcessName -eq 'Riot Client' }
    if (-not $left) { Write-Host "Riot Client closed."; return }
    Start-Sleep -Milliseconds 500
  }
  throw "Riot Client did not close in 10s."
}

$activeFile = Join-Path $store '_active.txt'
function Get-Active { if (Test-Path $activeFile) { (Get-Content $activeFile -Raw).Trim() } else { '' } }
function Set-Active($n) { Set-Content -Path $activeFile -Value $n -Encoding ASCII }
# Save the live session back to the account that is currently in use
# (Riot may refresh the session file while the client runs).
function Save-Back {
  $a = Get-Active
  if ($a -and (Test-Path $session)) {
    Copy-Item $session (Join-Path $store "$a.yaml") -Force
    Write-Host "Saved live session back to '$a' ($((Get-Item $session).Length) bytes)."
  }
}

function Start-Riot {
  $exe = (Get-Content $installs -Raw | ConvertFrom-Json).rc_default
  Write-Host "Starting $exe"
  Start-Process -FilePath $exe -ArgumentList '--launch-product=riot_client'
}

switch ($Mode) {
  'files' {
    Write-Host "Riot Client Data folder: $dataDir"
    Get-ChildItem $dataDir -Force | ForEach-Object {
      Write-Host ("  {0,-45} {1,8} bytes  {2}" -f $_.Name, $_.Length, $_.LastWriteTime)
    }
  }
  'list' {
    Get-ChildItem $store -Filter *.yaml | ForEach-Object { Write-Host ("  {0}  ({1})" -f $_.BaseName, $_.LastWriteTime) }
  }
  'capture' {
    if (-not $Name) { throw "Need -Name" }
    Assert-NoGame
    Stop-Riot
    if (-not (Test-Path $session)) { throw "No session file. Did you tick 'Stay signed in' when logging in?" }
    Copy-Item $session (Join-Path $store "$Name.yaml") -Force
    Set-Active $Name
    Write-Host "Saved session '$Name' ($((Get-Item $session).Length) bytes). Active = $Name"
    Start-Riot
  }
  'switch' {
    if (-not $Name) { throw "Need -Name" }
    $src = Join-Path $store "$Name.yaml"
    if (-not (Test-Path $src)) { throw "No saved session '$Name'. Run -Mode capture first." }
    Assert-NoGame
    Stop-Riot
    Save-Back
    Copy-Item $src $session -Force
    Set-Active $Name
    Write-Host "Session '$Name' put in place. Active = $Name"
    Start-Riot
  }
  'logout' {
    Assert-NoGame
    Stop-Riot
    Save-Back
    if (Test-Path $session) {
      Remove-Item $session -Force
      Write-Host "Session removed from Riot Client (saved copy kept)."
    } else { Write-Host "No session file was present." }
    Set-Active ''
    Start-Riot
  }
}
