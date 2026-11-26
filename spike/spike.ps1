# Valorant Settings Carrier - Task 1 spike (throwaway)
# Run on Windows PowerShell 5.1 or PowerShell 7 while Riot Client is open and logged in.
#
#   .\spike.ps1 -Mode probe                 # check which local endpoints exist (prints key names only, no tokens)
#   .\spike.ps1 -Mode dump                  # save current settings to spike-out\
#   .\spike.ps1 -Mode diff                  # read twice, list keys that change by themselves
#   .\spike.ps1 -Mode put -File <file.json> # upload a dumped JSON file to the server
#
# Does NOT touch game memory. Only calls the Riot Client local API + player-preferences service.

param(
  [ValidateSet('probe','dump','diff','put')] [string]$Mode = 'dump',
  [string]$File
)
$ErrorActionPreference = 'Stop'
$out = Join-Path $PSScriptRoot 'spike-out'
New-Item -ItemType Directory -Force -Path $out | Out-Null

# --- accept the self-signed cert ONLY for 127.0.0.1 ---
if ($PSVersionTable.PSVersion.Major -lt 6) {
  Add-Type @"
using System.Net; using System.Net.Security; using System.Security.Cryptography.X509Certificates;
public static class LocalCert {
  public static void Enable() {
    ServicePointManager.ServerCertificateValidationCallback = (s, c, ch, e) => {
      var r = s as HttpWebRequest;
      if (r != null && r.RequestUri.Host == "127.0.0.1") return true;
      return e == SslPolicyErrors.None;
    };
  }
}
"@
  [LocalCert]::Enable()
  [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
}
function Invoke-Local($path) {
  $uri = "https://127.0.0.1:$($script:port)$path"
  if ($PSVersionTable.PSVersion.Major -ge 6) {
    return Invoke-RestMethod -Uri $uri -Headers $script:localAuth -SkipCertificateCheck
  }
  return Invoke-RestMethod -Uri $uri -Headers $script:localAuth
}

# --- 1. lockfile ---
$lockPath = Join-Path $env:LOCALAPPDATA 'Riot Games\Riot Client\Config\lockfile'
if (-not (Test-Path $lockPath)) { throw "lockfile not found ($lockPath). Open Riot Client and log in first." }
$parts = (Get-Content $lockPath -Raw).Trim().Split(':')
$script:port = $parts[2]
$pw = $parts[3]
$b = [Convert]::ToBase64String([Text.Encoding]::ASCII.GetBytes("riot:$pw"))
$script:localAuth = @{ Authorization = "Basic $b" }
Write-Host "lockfile OK - port $port"

# --- probe: which local endpoints answer right now? ---
if ($Mode -eq 'probe') {
  $game = [bool](Get-Process -Name 'VALORANT-Win64-Shipping' -ErrorAction SilentlyContinue)
  Write-Host "game running: $game"
  $paths = @(
    '/entitlements/v1/token',
    '/rso-auth/v1/authorization/access-token',
    '/rso-auth/v1/authorization/userinfo',
    '/rso-auth/v2/authorizations',
    '/riot-client-auth/v1/userinfo',
    '/chat/v1/session',
    '/product-session/v1/external-sessions'
  )
  foreach ($p in $paths) {
    try {
      $r = Invoke-Local $p
      $keys = if ($r -is [System.Array]) { "array[$($r.Count)]" } else { ($r.PSObject.Properties.Name -join ',') }
      Write-Host ("OK   {0}  keys: {1}" -f $p, $keys)
    } catch {
      $code = $null
      if ($_.Exception.Response) { $code = [int]$_.Exception.Response.StatusCode }
      Write-Host ("FAIL {0}  HTTP {1}" -f $p, $code)
    }
  }
  return
}

# --- 2. token + entitlement + puuid ---
$ent = Invoke-Local '/entitlements/v1/token'
$puuid = $ent.subject
Write-Host "puuid: $puuid"
$remoteHeaders = @{
  Authorization            = "Bearer $($ent.accessToken)"
  'X-Riot-Entitlements-JWT' = $ent.token
}

# --- 3. region (for the record; player-preferences may be a global host) ---
try {
  $sessions = Invoke-Local '/product-session/v1/external-sessions'
  $args_ = ($sessions.PSObject.Properties.Value | ForEach-Object { $_.launchConfiguration.arguments }) -join ' '
  if ($args_ -match '-ares-deployment=(\S+)') { Write-Host "ares-deployment: $($Matches[1])" }
} catch { Write-Host "(could not read external-sessions - game probably not open; skipped)" }

$prefHost = 'https://player-preferences-usw2.pp.sgp.pvp.net'
$getUri = "$prefHost/playerPref/v3/getPreference/Ares.PlayerSettings"
$putUri = "$prefHost/playerPref/v3/savePreference"

function Decode($b64) {
  $bytes = [Convert]::FromBase64String($b64)
  $ms = New-Object IO.MemoryStream(,$bytes)
  $ds = New-Object IO.Compression.DeflateStream($ms, [IO.Compression.CompressionMode]::Decompress)
  $sr = New-Object IO.StreamReader($ds, [Text.Encoding]::UTF8)
  return $sr.ReadToEnd()
}
function Encode($json) {
  $ms = New-Object IO.MemoryStream
  $ds = New-Object IO.Compression.DeflateStream($ms, [IO.Compression.CompressionMode]::Compress, $true)
  $bytes = [Text.Encoding]::UTF8.GetBytes($json)
  $ds.Write($bytes, 0, $bytes.Length); $ds.Dispose()
  return [Convert]::ToBase64String($ms.ToArray())
}
function Get-Settings {
  $r = Invoke-RestMethod -Uri $getUri -Headers $remoteHeaders
  return Decode $r.data
}
$gameRunning = [bool](Get-Process -Name 'VALORANT-Win64-Shipping' -ErrorAction SilentlyContinue)
Write-Host "game running: $gameRunning"

switch ($Mode) {
  'dump' {
    $json = Get-Settings
    $f = Join-Path $out ("settings-{0}-{1:yyyyMMdd-HHmmss}.json" -f $puuid.Substring(0,8), (Get-Date))
    Set-Content -Path $f -Value $json -Encoding UTF8
    Write-Host "Saved: $f ($($json.Length) chars)"
  }
  'diff' {
    $a = Get-Settings | ConvertFrom-Json
    Start-Sleep -Seconds 3
    $c = Get-Settings | ConvertFrom-Json
    $diff = $a.PSObject.Properties.Name | Where-Object {
      ($a.$_ | ConvertTo-Json -Depth 20 -Compress) -ne ($c.$_ | ConvertTo-Json -Depth 20 -Compress)
    }
    Write-Host "Top-level keys that changed between 2 reads: $($diff -join ', ')"
    Write-Host "All top-level keys: $($a.PSObject.Properties.Name -join ', ')"
  }
  'put' {
    if (-not $File) { throw "Need -File <file.json>" }
    $json = Get-Content $File -Raw
    $body = @{ type = 'Ares.PlayerSettings'; data = (Encode $json) } | ConvertTo-Json
    Invoke-RestMethod -Method Put -Uri $putUri -Headers $remoteHeaders -Body $body -ContentType 'application/json' | Out-Null
    Write-Host "Uploaded $File for $puuid"
  }
}
