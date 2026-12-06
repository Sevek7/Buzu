param([string]$Model = 'qwen3.5:4b')
$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$runtimeRoot = Join-Path $projectRoot '.runtime'
$runtimeExe = Join-Path $runtimeRoot 'ollama/ollama.exe'
New-Item -ItemType Directory -Force -Path $runtimeRoot | Out-Null
if (-not (Test-Path -LiteralPath $runtimeExe)) {
    $version = 'v0.40.16'
    $archive = Join-Path $runtimeRoot 'ollama-windows-amd64.zip'
    $releaseUrl = "https://github.com/ollama/ollama/releases/download/$version"
    if (-not (Test-Path -LiteralPath $archive)) { Invoke-WebRequest "$releaseUrl/ollama-windows-amd64.zip" -OutFile $archive }
    $response = Invoke-WebRequest "$releaseUrl/sha256sum.txt"
    $manifest = if ($response.Content -is [byte[]]) { [Text.Encoding]::UTF8.GetString($response.Content) } else { $response.Content }
    $entry = ($manifest -split "`n" | Where-Object { $_.Trim() -match '\s(?:\./)?ollama-windows-amd64\.zip$' })
    $expected = ($entry -split '\s+')[0]
    if (-not $expected -or (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expected) { throw 'Official Ollama checksum mismatch. No executable was started.' }
    Expand-Archive -LiteralPath $archive -DestinationPath (Join-Path $runtimeRoot 'ollama') -Force
}
$env:OLLAMA_HOST = '127.0.0.1:11435'
$env:OLLAMA_MODELS = Join-Path $runtimeRoot 'models'
$env:OLLAMA_NO_CLOUD = '1'
$env:OLLAMA_KEEP_ALIVE = '0'
$ownedServer = $null
try {
    try { $null = Invoke-RestMethod 'http://127.0.0.1:11435/api/version' -TimeoutSec 1 } catch {
        $ownedServer = Start-Process -FilePath $runtimeExe -ArgumentList 'serve' -PassThru -WindowStyle Hidden -RedirectStandardOutput (Join-Path $runtimeRoot 'setup-server.log') -RedirectStandardError (Join-Path $runtimeRoot 'setup-server-error.log')
        $ready = $false
        for ($attempt = 0; $attempt -lt 60; $attempt++) { try { $null = Invoke-RestMethod 'http://127.0.0.1:11435/api/version' -TimeoutSec 1; $ready = $true; break } catch { Start-Sleep -Milliseconds 150 } }
        if (-not $ready) { throw 'Ollama did not start.' }
    }
    & $runtimeExe pull $Model
    if ($LASTEXITCODE -ne 0) { throw 'Model download failed. Run this script again to resume.' }
    & $runtimeExe list
} finally {
    if ($ownedServer -and -not $ownedServer.HasExited) { Stop-Process -InputObject $ownedServer; $ownedServer.WaitForExit(5000) | Out-Null }
}
