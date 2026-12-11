# Binh Dan Manager - v3 spike (step 2): read YOUR OWN daily store without the game.
# ASCII-only. Uses your own saved refresh token to get a token, then asks Riot
# for your own store. Prints ONLY: step status, whether the refresh token
# rotated, and the 4 daily skin names + price. NEVER prints a token/cookie.
# No files are changed. Safe to paste the whole output back.
#
#   .\shop-read.ps1                # tries shard "ap" (Vietnam/VNG)
#   .\shop-read.ps1 -Shard ap
#
# IMPORTANT follow-up after this: use the app to switch to this same account and
# check it still logs straight in. That is the real "did it break switching" test.

param([string]$Shard = 'ap')
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$session = Join-Path $env:LOCALAPPDATA 'Riot Games\Riot Client\Data\RiotGamesPrivateSettings.yaml'
$raw = Get-Content $session -Raw
$m = [regex]::Match($raw, '(?m)^\s*refresh_token:\s*"?([^"\r\n]+)"?\s*$')
if (-not $m.Success) { throw "refresh_token not found in session file." }
$oldRt = $m.Groups[1].Value.Trim()
Write-Host "refresh_token read from session (len $($oldRt.Length))"

function Status($r) { if ($r) { [int]$r.StatusCode } else { 0 } }

# --- 1. refresh token -> access token ---
$body = "grant_type=refresh_token&refresh_token=$([uri]::EscapeDataString($oldRt))&client_id=riot-client"
try {
  $tok = Invoke-RestMethod -Method Post -Uri 'https://auth.riotgames.com/token' `
    -ContentType 'application/x-www-form-urlencoded' -Body $body `
    -Headers @{ 'User-Agent' = 'RiotClient/90.0.0.0 rso-auth' }
} catch {
  $resp = $_.Exception.Response
  $code = Status $resp
  $err = ''
  try { $err = (New-Object IO.StreamReader($resp.GetResponseStream())).ReadToEnd() } catch {}
  $oauthErr = ([regex]::Match($err, '"error"\s*:\s*"([^"]+)"')).Groups[1].Value
  Write-Host "STEP 1 token refresh FAILED  HTTP $code  error=$oauthErr"
  Write-Host "(If error is invalid_client or the host 404s, the token endpoint/params differ for VNG - tell me the HTTP code.)"
  return
}
$access = $tok.access_token
$newRt = $tok.refresh_token
Write-Host "STEP 1 token refresh OK"
if ($newRt) {
  if ($newRt -eq $oldRt) { Write-Host "  refresh token rotated: NO (saved session stays valid)" }
  else { Write-Host "  refresh token rotated: YES (saved session is now stale - switching this acc would need the new token written back)" }
} else {
  Write-Host "  refresh token rotated: no new token returned"
}

# --- 2. entitlement + puuid (puuid from id_token 'sub', not printed) ---
$ent = Invoke-RestMethod -Method Post -Uri 'https://entitlements.auth.riotgames.com/api/token/v1' `
  -Headers @{ Authorization = "Bearer $access" } -ContentType 'application/json' -Body '{}'
$entToken = $ent.entitlements_token
$payload = ($tok.id_token -split '\.')[1].Replace('-', '+').Replace('_', '/')
switch ($payload.Length % 4) { 2 { $payload += '==' } 3 { $payload += '=' } }
$puuid = (([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($payload))) | ConvertFrom-Json).sub
Write-Host "STEP 2 entitlement + account id OK"

# --- 3. client version (public community data) ---
$ver = (Invoke-RestMethod 'https://valorant-api.com/v1/version').data.riotClientVersion
$platform = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes('{"platformType":"PC","platformOS":"Windows","platformOSVersion":"10.0.19042.1.256.64bit","platformChipset":"Unknown"}'))

# --- 4. storefront ---
$h = @{ Authorization = "Bearer $access"; 'X-Riot-Entitlements-JWT' = $entToken; 'X-Riot-ClientVersion' = $ver; 'X-Riot-ClientPlatform' = $platform }
$storeUri = "https://pd.$Shard.a.pvp.net/store/v3/storefront/$puuid"
try {
  $store = Invoke-RestMethod -Method Post -Uri $storeUri -Headers $h -ContentType 'application/json' -Body '{}'
} catch {
  Write-Host "STEP 4 storefront FAILED  HTTP $(Status $_.Exception.Response)  (wrong shard? try -Shard na/eu/kr; tell me the code)"
  return
}
Write-Host "STEP 4 storefront OK (shard $Shard)"

# --- 5. resolve the 4 daily skins to names (public community data) ---
$offers = $store.SkinsPanelLayout.SingleItemStoreOffers
$secs = $store.SkinsPanelLayout.SingleItemOffersRemainingDurationInSeconds
$levels = (Invoke-RestMethod 'https://valorant-api.com/v1/weapons/skinlevels').data
Write-Host ""
Write-Host "DAILY STORE (resets in ~$([math]::Round($secs/3600,1)) h):"
foreach ($o in $offers) {
  $id = $o.OfferID
  $vp = ($o.Cost.PSObject.Properties | Select-Object -First 1).Value
  $name = ($levels | Where-Object { $_.uuid -eq $id } | Select-Object -First 1).displayName
  if (-not $name) { $name = "(unknown id $id)" }
  Write-Host ("  - {0}  {1} VP" -f $name, $vp)
}
Write-Host ""
Write-Host "Compare these 4 with your in-game store. Then switch to this account in the app to confirm login still works."
