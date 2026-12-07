function Get-DeploymentTarget($Config) {
    $port = 22
    if ($Config.Port -and (-not [int]::TryParse("$($Config.Port)", [ref]$port) -or $port -lt 1 -or $port -gt 65535)) {
        throw 'SSH port must be between 1 and 65535.'
    }
    $user = $Config.User
    $server = $Config.Server
    $dir = $Config.RemoteDir
    if ($user -cnotmatch '^[A-Za-z_][A-Za-z0-9_.-]*$') { throw 'Invalid SSH user.' }
    $scpHost = $server
    if ($server -notmatch '^[A-Za-z0-9][A-Za-z0-9.-]*$') {
        $ip = $null
        if ($server -notmatch '^[0-9A-Fa-f:.]+$' -or -not [System.Net.IPAddress]::TryParse($server, [ref]$ip) -or $ip.AddressFamily -ne 'InterNetworkV6') {
            throw 'Enter an SSH hostname or IP address.'
        }
        $scpHost = "[$server]"
    }
    if ($dir -notmatch '^(~/|/)?[A-Za-z0-9_][A-Za-z0-9_./-]*$' -or $dir -match '(^|/)\.{1,2}(/|$)') {
        throw 'Enter a deployment directory such as ~/lightweight-wol-webui.'
    }
    [pscustomobject]@{
        Port = $port
        User = $user
        RemoteDir = $dir.TrimEnd('/')
        Ssh = "$user@$server"
        Scp = "$user@$scpHost"
    }
}

function Invoke-DeploymentSsh($Target, [string]$Command, [switch]$Tty) {
    $options = @('-p', $Target.Port)
    if ($Tty) { $options += '-t' }
    ssh @options $Target.Ssh $Command
    if ($LASTEXITCODE -ne 0) { throw "Remote command failed (exit code $LASTEXITCODE)." }
}
