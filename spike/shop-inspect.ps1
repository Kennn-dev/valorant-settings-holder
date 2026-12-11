# Binh Dan Manager - v3 spike (step 1 of 2): INSPECT the session file only.
# ASCII-only (Windows PowerShell 5.1).
#
# This reads YOUR OWN currently-signed-in session file on THIS PC and reports
# its SHAPE so we can read your own daily store later. It does NOT print any
# cookie or token value, makes NO network calls, and changes nothing.
# Safe to paste the whole output back.
#
#   .\shop-inspect.ps1

$ErrorActionPreference = 'Stop'
$session = Join-Path $env:LOCALAPPDATA 'Riot Games\Riot Client\Data\RiotGamesPrivateSettings.yaml'
if (-not (Test-Path $session)) {
  throw "No session file. Sign in to Riot Client with 'Stay signed in' first."
}

$raw = Get-Content $session -Raw
Write-Host ("session file: {0} bytes" -f $raw.Length)

# Top-level YAML keys (structure only).
$keys = [regex]::Matches($raw, '(?m)^([A-Za-z0-9_\-]+):') | ForEach-Object { $_.Groups[1].Value } | Select-Object -Unique
Write-Host ("top-level keys: {0}" -f ($keys -join ', '))

# Which login cookies are present, and how long each value is (NEVER the value).
foreach ($name in 'ssid','clid','csid','tdid','sub','asid') {
  $m = [regex]::Match($raw, "(?s)name:\s*`"?$name`"?.*?value:\s*`"?([^`"\r\n]+)")
  if (-not $m.Success) {
    $m = [regex]::Match($raw, "(?s)`"?$name`"?\s*:\s*`"?([^`"\r\n]+)")
  }
  if ($m.Success) {
    Write-Host ("cookie {0,-5}: present, value length {1}" -f $name, $m.Groups[1].Value.Trim().Length)
  } else {
    Write-Host ("cookie {0,-5}: not found" -f $name)
  }
}

# Any obvious region/shard hint already stored (name only, no value).
foreach ($hint in 'region','affinity','shard','pp','live') {
  if ($raw -match "(?i)$hint") { Write-Host ("mentions '{0}': yes" -f $hint) }
}

# Rough shape of the cookie section so I can write the parser correctly.
$cookieBlock = [regex]::Match($raw, '(?s)cookies?\s*:.*?(\r?\n[A-Za-z0-9_\-]+:|$)')
if ($cookieBlock.Success) {
  $lines = ($cookieBlock.Value -split "`n" | Select-Object -First 6) -replace 'value:\s*.*', 'value: <hidden>'
  Write-Host "cookie section shape (values hidden):"
  $lines | ForEach-Object { Write-Host ("  " + $_.TrimEnd()) }
}
