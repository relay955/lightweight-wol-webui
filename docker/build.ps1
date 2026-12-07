param(
    [string]$Image = 'lightweight-wol-webui:local',
    [string]$OutputPath = (Join-Path $PSScriptRoot 'lightweight-wol-webui.tar'),
    [ValidateSet('linux/amd64', 'linux/arm64')]
    [string]$Platform = 'linux/amd64'
)

$ErrorActionPreference = 'Stop'
$dockerfile = Join-Path $PSScriptRoot 'Dockerfile'
$context = Split-Path -Parent $PSScriptRoot
$archive = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputPath)

if (Test-Path -LiteralPath $archive -PathType Container) {
    throw "The output path is a directory: $archive"
}

docker build --platform $Platform --file $dockerfile --tag $Image $context
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$partialArchive = "$archive.$([Guid]::NewGuid().ToString('N')).partial"
try {
    docker image save --output $partialArchive $Image
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Move-Item -LiteralPath $partialArchive -Destination $archive -Force
    Write-Output "Saved $Image to $archive"
} finally {
    if (Test-Path -LiteralPath $partialArchive) {
        Remove-Item -LiteralPath $partialArchive -Force
    }
}
