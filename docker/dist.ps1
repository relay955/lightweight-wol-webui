$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'deploy-common.ps1')

$project = 'lightweight-wol-webui'
$configPath = Join-Path $PSScriptRoot 'dist.config.json'
$files = @("$project.tar", 'docker-compose.yml') | ForEach-Object { Join-Path $PSScriptRoot $_ }

$exitCode = 0
try {
    if (-not (Test-Path -LiteralPath $configPath -PathType Leaf)) {
        throw 'dist.config.json not found. Run setup.ps1 first.'
    }
    $config = Get-Content -LiteralPath $configPath -Raw -Encoding UTF8 | ConvertFrom-Json
    $target = Get-DeploymentTarget $config
    $dir = $target.RemoteDir
    Write-Output "Using $($target.Ssh) on port $($target.Port), directory $dir"

    $remote = @(ssh -p $target.Port $target.Ssh "cd $dir && test -f .env && test -x load.sh && test -x start.sh && test -x stop.sh && docker info >/dev/null && uname -m && docker compose config --images")
    if ($LASTEXITCODE -ne 0 -or $remote.Count -ne 2) {
        throw 'Could not read the server platform and Compose image. Run setup.ps1 and check SSH and Docker access.'
    }
    $platform = switch ($remote[0]) {
        'x86_64' { 'linux/amd64' }
        'aarch64' { 'linux/arm64' }
        default { throw "Unsupported server architecture: $($remote[0])" }
    }
    $image = $remote[1]
    if ($image -notmatch '^[A-Za-z0-9][A-Za-z0-9._:/-]*$') {
        throw 'Invalid image name in the server Compose configuration.'
    }

    & (Join-Path $PSScriptRoot 'build.ps1') -Image $image -Platform $platform
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $stage = ".deploy-$([Guid]::NewGuid().ToString('N'))"
    Invoke-DeploymentSsh $target "cd $dir && mkdir -m 700 -- $stage"
    scp -P $target.Port @files "$($target.Scp):$dir/$stage/"
    if ($LASTEXITCODE -ne 0) { throw 'Could not upload the image archive and Compose file.' }

    $deploy = @(
        "cd $dir"
        "docker compose --project-directory . --env-file .env -f $stage/docker-compose.yml config --quiet"
        "mv -- $stage/$project.tar $project.tar"
        './load.sh'
        "mv -- $stage/docker-compose.yml docker-compose.yml"
        "rmdir -- $stage"
        './stop.sh'
        './start.sh'
    ) -join ' && '
    Invoke-DeploymentSsh $target $deploy
    Write-Output "Deployed $image to $($target.Ssh)."
} catch {
    Write-Host "ERROR: $_" -ForegroundColor Red
    $exitCode = 1
} finally {
    Start-Sleep -Seconds 4
}
exit $exitCode
