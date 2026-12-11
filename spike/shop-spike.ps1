# Binh Dan Manager - v3 spike: read today's Valorant store from a SAVED session,
# without opening Riot Client or the game (approach B).
# ASCII-only on purpose (Windows PowerShell 5.1).
#
# It uses the "Stay signed in" cookie in the saved session to ask Riot's auth
# server for a token, then reads the storefront. It prints skin UUIDs/names only.
# The session file is as sensitive as a password - do not send it to anyone.
#
#   .\shop-spike.ps1 -Mode token                 # can we get a token from the live session? (safe)
#   .\shop-spike.ps1 -Mode shop  -Shard ap       # token + today's 4 skins (names via valorant-api.com)
#   .\shop-spike.ps1 -Mode session-safe          # THE KEY TEST: does getting a token break the saved session?
#
# -Shard: ap (Asia Pacific, likely for VNG), na, eu, kr. Default ap.

param(
  [ValidateSet('token','shop','session-safe')] [string]$Mode = 'token',
  [string]$Shard = 'ap'
)
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$dataDir = Join-Path $env:LOCALAPPDATA 'Riot Games\Riot Client\Data'
$session = Join-Path $dataDir 'RiotGamesPrivateSettings.yaml'
if (-not (Test-Path $session)) { throw "No saved session. Log in with 'Stay signed in' ticked first." }

function Get-SsidFromFile($path) {
  # The yaml stores auth cookies; pull the ssid cookie value by name.
  $raw = Get-Content $path -Raw
  $m = [regex]::Match($raw, '(?is)name:\s*ssid\s*.*?value:\s*"?([^"\r\n]+)')
  if (-not $m.Success) { $m = [regex]::Match($raw, '(?i)ssid[^A-Za-z0-9_\-\.]+([A-Za-z0-9_\-\.]{40,})') }
  if ($m.Success) { return $m.Groups[1].Value.Trim() }
  return $null
}

# --- cookie reauth: saved cookies -> access token (no game, no Riot Client) ---
function Get-Tokens {
  $ssid = Get-SsidFromFile $session
  if (-not $ssid) { throw "Could not find the ssid cookie in the session file." }
  $web = New-Object Microsoft.PowerShell.Commands.WebRequestSession
  $web.Cookies.Add((New-Object Net.Cookie('ssid', $ssid, '/', 'auth.riotgames.com')))
  $authUrl = 'https://auth.riotgames.com/authorize?redirect_uri=https%3A%2F%2Fplayvalorant.com%2Fopt_in&client_id=play-valorant-web-prod&response_type=token%20id_token&nonce=1&scope=account%20openid'
  try {
    $r = Invoke-WebRequest -Uri $authUrl -WebSession $web -MaximumRedirection 0 -ErrorAction SilentlyContinue
    $loc = $r.Headers.Location
  } catch {
    $loc = $_.Exception.Response.Headers['Location']
  }
  if (-not $loc) { throw "No redirect from auth server - the saved session is probably expired." }
  $m = [regex]::Match($loc, 'access_token=([^&]+)')
  if (-not $m.Success) { throw "Auth redirect had no access_token (login_required => session expired)." }
  $access = $m.Groups[1].Value
  $entResp = Invoke-RestMethod -Method Post -Uri 'https://entitlements.auth.riotgames.com/api/token/v1' `
    -Headers @{ Authorization = "Bearer $access" } -ContentType 'application/json' -Body '{}'
  $info = Invoke-RestMethod -Uri 'https://auth.riotgames.com/userinfo' -Headers @{ Authorization = "Bearer $access" }
  return [pscustomobject]@{ access = $access; ent = $entResp.entitlements_token; puuid = $info.sub }
}

function Get-ClientVersion {
  try { return (Invoke-RestMethod 'https://valorant-api.com/v1/version').data.riotClientVersion }
  catch { return 'release-10.00-shipping-0-000000' }
}

switch ($Mode) {
  'token' {
    $t = Get-Tokens
    Write-Host "OK - got a token from the saved session (no game opened)."
    Write-Host ("puuid: {0}..." -f $t.puuid.Substring(0,8))
    Write-Host ("access token length: {0}, entitlement length: {1}" -f $t.access.Length, $t.ent.Length)
  }
  'shop' {
    $t = Get-Tokens
    $ver = Get-ClientVersion
    $plat = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes('{"platformType":"PC","platformOS":"Windows","platformOSVersion":"10.0.19042.1.256.64bit","platformChipset":"Unknown"}'))
    $headers = @{
      Authorization = "Bearer $($t.access)"
      'X-Riot-Entitlements-JWT' = $t.ent
      'X-Riot-ClientVersion' = $ver
      'X-Riot-ClientPlatform' = $plat
    }
    $uri = "https://pd.$Shard.a.pvp.net/store/v3/storefront/$($t.puuid)"
    $store = Invoke-RestMethod -Method Post -Uri $uri -Headers $headers -ContentType 'application/json' -Body '{}'
    $offerIds = $store.SkinsPanelLayout.SingleItemOffers
    if (-not $offerIds) { $offerIds = $store.SkinsPanelLayout.SingleItemStoreOffers.OfferID }
    $secs = $store.SkinsPanelLayout.SingleItemOffersRemainingDurationInSeconds
    Write-Host ("Shop resets in {0:n1} hours." -f ($secs/3600))
    $skins = (Invoke-RestMethod 'https://valorant-api.com/v1/weapons/skinlevels').data
    Write-Host "Today's 4 skins:"
    foreach ($id in $offerIds) {
      $s = $skins | Where-Object { $_.uuid -eq $id } | Select-Object -First 1
      Write-Host ("  - {0}" -f ($(if ($s) { $s.displayName } else { $id })))
    }
  }
  'session-safe' {
    $before = Get-SsidFromFile $session
    Write-Host ("ssid before: ...{0} (len {1})" -f $before.Substring([Math]::Max(0,$before.Length-6)), $before.Length)
    for ($i=1; $i -le 4; $i++) {
      $t = Get-Tokens
      Write-Host ("  token request #{0}: OK (puuid {1}...)" -f $i, $t.puuid.Substring(0,8))
      Start-Sleep -Seconds 2
    }
    $after = Get-SsidFromFile $session
    Write-Host ("ssid after:  ...{0} (len {1})" -f $after.Substring([Math]::Max(0,$after.Length-6)), $after.Length)
    if ($before -eq $after) {
      Write-Host "SESSION FILE UNCHANGED after 4 token requests."
    } else {
      Write-Host "WARNING: ssid in the session file CHANGED - getting a token may affect account switching."
    }
    Write-Host ""
    Write-Host "Now switch to THIS account with the app (or session-spike.ps1 -Mode switch)."
    Write-Host "If Riot goes straight in, approach B is safe. If it shows the login screen, it is not."
  }
}
