$ErrorActionPreference = "Stop"

$payload = [Console]::In.ReadToEnd()
if ([string]::IsNullOrWhiteSpace($payload)) {
    exit 0
}

$log = Join-Path $PSScriptRoot "events.log"
Add-Content -LiteralPath $log -Value $payload -Encoding UTF8
