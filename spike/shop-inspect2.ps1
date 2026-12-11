# Binh Dan Manager - v3 spike (step 1b): is the login blob READABLE or ENCRYPTED?
# ASCII-only. Reads your own session file, prints STRUCTURE ONLY (key names,
# value lengths, and a coarse type guess). Never prints a value, no network.
# Safe to paste the whole output back.
#
#   .\shop-inspect2.ps1

$ErrorActionPreference = 'Stop'
$session = Join-Path $env:LOCALAPPDATA 'Riot Games\Riot Client\Data\RiotGamesPrivateSettings.yaml'
if (-not (Test-Path $session)) { throw "No session file found." }

function Classify([string]$v) {
  $v = $v.Trim().Trim('"')
  if ($v.Length -eq 0) { return "empty" }
  if ($v -match '[{}\[\]]') { return "json-ish len $($v.Length)" }
  if ($v -match '^[A-Za-z0-9+/=_\-]+$' -and $v.Length -gt 40) {
    $cls = "base64-ish len $($v.Length)"
    try {
      $pad = $v.Replace('-', '+').Replace('_', '/')
      switch ($pad.Length % 4) { 2 { $pad += '==' } 3 { $pad += '=' } }
      $bytes = [Convert]::FromBase64String($pad)
      $head = ($bytes[0..([Math]::Min(3, $bytes.Length - 1))])
      if ($head[0] -eq 123 -or $head[0] -eq 91) { $cls += " -> decodes to JSON (readable)" }
      elseif (($head | Where-Object { $_ -lt 9 -or ($_ -gt 13 -and $_ -lt 32) }).Count -gt 0) { $cls += " -> decodes to BINARY (likely encrypted)" }
      else { $cls += " -> decodes to text" }
    } catch { $cls += " -> not valid base64" }
    return $cls
  }
  return "scalar len $($v.Length)"
}

Get-Content $session | ForEach-Object {
  $line = $_
  if ($line -match '^(\s*)([A-Za-z0-9_\-\.]+)\s*:\s*(.*)$') {
    $indent = $matches[1]; $key = $matches[2]; $val = $matches[3]
    if ($val.Trim().Length -eq 0) {
      Write-Host ("{0}{1}:" -f $indent, $key)
    } else {
      Write-Host ("{0}{1}: [{2}]" -f $indent, $key, (Classify $val))
    }
  } elseif ($line -match '^(\s*)-\s*(.*)$') {
    Write-Host ("{0}- [{1}]" -f $matches[1], (Classify $matches[2]))
  }
}
