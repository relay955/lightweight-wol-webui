param([switch]$Reconfigure)

$ErrorActionPreference = 'Stop'
$utf8 = New-Object System.Text.UTF8Encoding $false
[Console]::OutputEncoding = $utf8
$OutputEncoding = $utf8
. (Join-Path $PSScriptRoot 'deploy-common.ps1')

$configPath = Join-Path $PSScriptRoot 'dist.config.json'
$serverScripts = @('load.sh', 'start.sh', 'stop.sh', 'logs.sh')
$envSpec = @(
    @{ Key = 'WOL_PORT'; Description = 'HTTP port on the Linux host (1024-65535)'; Default = '25533'; Required = $false; Pattern = '^\d{1,5}$'; Minimum = 1024; Maximum = 65535 }
    @{ Key = 'WOL_IMAGE'; Description = 'Local image name and tag'; Default = 'lightweight-wol-webui:local'; Required = $false; Pattern = '^[A-Za-z0-9][A-Za-z0-9._:/-]*$' }
    @{ Key = 'WOL_JWT_SECRET'; Description = '64 hex characters (Enter generates a secret on first setup)'; Required = $true; Secret = $true; Pattern = '^[0-9A-Fa-f]{64}$' }
    @{ Key = 'WOL_BROADCAST_IP'; Description = 'Directed IPv4 broadcast address of the target LAN'; Default = '192.168.0.255'; Required = $false; Pattern = '^(?:(?:25[0-5]|2[0-4][0-9]|1[0-9]{2}|[1-9]?[0-9])\.){3}(?:25[0-5]|2[0-4][0-9]|1[0-9]{2}|[1-9]?[0-9])$' }
)
$volumes = @(@{ Path = 'data'; Owner = '10001:10001'; Mode = '750' })

function Read-Setting([string]$Label, [string]$Default) {
    $hint = if ($Default) { " [$Default]" } else { '' }
    $value = (Read-Host "$Label$hint").Trim()
    if ($value) { return $value }
    return $Default
}

function New-JwtSecret {
    $bytes = New-Object byte[] 32
    $random = [Security.Cryptography.RandomNumberGenerator]::Create()
    try { $random.GetBytes($bytes) }
    finally { $random.Dispose() }
    return [BitConverter]::ToString($bytes).Replace('-', '').ToLowerInvariant()
}

function ConvertFrom-EnvValue([string]$Raw) {
    $value = $Raw.Trim()
    if ($value -match "^'([^']*)'\s*(?:#.*)?$") { return $Matches[1] }
    if ($value -match '^"((?:[^"\\]|\\.)*)"\s*(?:#.*)?$') {
        return [regex]::Replace($Matches[1], '\\([\\"$])', '$1')
    }
    return ($value -replace '\s+#.*$', '').TrimEnd()
}

function ConvertTo-EnvLine([string]$Key, [string]$Value) {
    if ($Value -match '^[A-Za-z0-9_./:@,+=-]*$') { return "$Key=$Value" }
    if ($Value -notmatch "'") { return "$Key='$Value'" }
    $escaped = $Value.Replace('\', '\\').Replace('"', '\"').Replace('$', '\$')
    return "$Key=`"$escaped`""
}

function Read-EnvValue($Item, [string]$Default) {
    $label = "$($Item.Key) - $($Item.Description)"
    while ($true) {
        if ($Item.Secret) {
            $hint = if ($Default) { ' [keep current]' } else { '' }
            $secure = Read-Host "$label$hint" -AsSecureString
            $pointer = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($secure)
            try { $value = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($pointer) }
            finally { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($pointer) }
        } else {
            $hint = if ($Default) { " [$Default]" } else { '' }
            $value = Read-Host "$label$hint"
        }
        if ($value -eq '') {
            $value = $Default
            if ($Item.Secret -and -not $value) { $value = New-JwtSecret }
        } elseif ($value -eq '-' -and -not $Item.Required) {
            $value = ''
        }

        if (($Item.Required -and -not $value) -or $value -match '[\x00-\x1f\x7f]' -or ($value -and $value -notmatch $Item.Pattern)) {
            Write-Warning "Invalid value for $($Item.Key). $($Item.Description)"
            continue
        }
        if ($value -and $Item.Minimum -and ([int]$value -lt $Item.Minimum -or [int]$value -gt $Item.Maximum)) {
            Write-Warning "Enter a port between $($Item.Minimum) and $($Item.Maximum)."
            continue
        }
        return $value
    }
}

$exitCode = 0
try {
    $saved = $null
    if (Test-Path -LiteralPath $configPath -PathType Leaf) {
        $saved = Get-Content -LiteralPath $configPath -Raw -Encoding UTF8 | ConvertFrom-Json
    }
    $config = $saved
    if (-not $saved -or $Reconfigure) {
        $defaultPort = if ($saved.Port) { $saved.Port } else { '22' }
        $defaultUser = if ($saved.User) { $saved.User } else { 'root' }
        $defaultDir = if ($saved.RemoteDir) { $saved.RemoteDir } else { '~/lightweight-wol-webui' }
        $config = [pscustomobject]@{
            Server = Read-Setting 'Server IP or hostname' $saved.Server
            Port = Read-Setting 'SSH port' $defaultPort
            User = Read-Setting 'SSH user' $defaultUser
            RemoteDir = Read-Setting 'Server deployment directory' $defaultDir
        }
    }
    $target = Get-DeploymentTarget $config
    $dir = $target.RemoteDir
    Write-Output "Checking $($target.Ssh) on port $($target.Port), directory $dir"
    Invoke-DeploymentSsh $target "docker --version && docker compose version && mkdir -p -- $dir"
    $config | ConvertTo-Json | Set-Content -LiteralPath $configPath -Encoding UTF8

    ssh -p $target.Port $target.Ssh 'docker info >/dev/null 2>&1'
    if ($LASTEXITCODE -ne 0) {
        Write-Warning "Docker daemon access failed. If needed, run sudo usermod -aG docker $($target.User) on the server and log in again."
    }

    $sudo = if ($target.User -eq 'root') { '' } else { 'sudo ' }
    foreach ($volume in $volumes) {
        $path = "./$($volume.Path)"
        Invoke-DeploymentSsh $target "cd $dir && mkdir -p -- $path && ${sudo}chown -R $($volume.Owner) $path && ${sudo}chmod $($volume.Mode) $path" -Tty:($sudo -ne '')
    }

    Write-Output 'Enter keeps the displayed value. Set an optional value to - to use the Compose default.'
    $specKeys = $envSpec.Key
    $current = @{}
    $otherLines = [System.Collections.Generic.List[string]]::new()
    $existing = Invoke-DeploymentSsh $target "cd $dir && if test -f .env; then cat .env; fi"
    foreach ($line in $existing) {
        if ($line -cmatch '^\s*(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*[:=](.*)$' -and $specKeys -ccontains $Matches[1]) {
            $current[$Matches[1]] = ConvertFrom-EnvValue $Matches[2]
        } else {
            $otherLines.Add($line)
        }
    }

    $values = [ordered]@{}
    foreach ($item in $envSpec) {
        $default = if ($current.ContainsKey($item.Key)) { $current[$item.Key] } else { $item.Default }
        $values[$item.Key] = Read-EnvValue $item $default
    }
    foreach ($item in $envSpec) {
        $shown = if ($item.Secret) { '********' } else { $values[$item.Key] }
        Write-Output "  $($item.Key)=$shown"
    }
    $answer = (Read-Host 'Write these values to the server .env? [Y/n]').Trim()
    if ($answer -and $answer -notmatch '^(y|yes)$') { throw 'Setup cancelled before updating .env.' }

    $lines = @($values.GetEnumerator() | ForEach-Object { ConvertTo-EnvLine $_.Key $_.Value }) + $otherLines.ToArray()
    $writeEnv = 'umask 077 && tmp=$(mktemp .env.XXXXXX) && { tr -d ''\r'' > $tmp && mv -- $tmp .env && chmod 600 .env; }'
    ($lines -join "`n") | ssh -p $target.Port $target.Ssh "cd $dir && $writeEnv"
    if ($LASTEXITCODE -ne 0) { throw 'Could not write the server .env.' }

    $uploads = @($serverScripts + 'docker-compose.yml' | ForEach-Object { Join-Path $PSScriptRoot $_ })
    scp -P $target.Port @uploads "$($target.Scp):$dir/"
    if ($LASTEXITCODE -ne 0) { throw 'Could not upload Compose and its server scripts.' }
    Invoke-DeploymentSsh $target "cd $dir && chmod 700 $($serverScripts -join ' ') && docker compose config --quiet"
    Write-Output 'Setup complete. Deploy with dist.ps1.'
} catch {
    Write-Host "ERROR: $_" -ForegroundColor Red
    $exitCode = 1
} finally {
    Start-Sleep -Seconds 4
}
exit $exitCode
