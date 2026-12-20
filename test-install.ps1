$ErrorActionPreference = 'Stop'
$fixture = Join-Path $PSScriptRoot ('target\install test ' + [guid]::NewGuid())
$binary = Join-Path $PSScriptRoot 'target\release\iris-arc.exe'
$expected = (Get-FileHash -LiteralPath $binary).Hash
$original = $env:Path
function Invoke-RestMethod {
    param([string]$Uri,[switch]$UseBasicParsing)
    if ($Uri -ne 'https://github.com/jkd-1142/iris-arc/releases/download/v2.0.1/iris-arc-windows-x64.exe.sha256') { throw 'Wrong checksum URL' }
    return $expected
}
function Invoke-WebRequest {
    param([string]$Uri,[switch]$UseBasicParsing,[string]$OutFile)
    if ($Uri -ne 'https://github.com/jkd-1142/iris-arc/releases/download/v2.0.1/iris-arc-windows-x64.exe') { throw 'Wrong binary URL' }
    Copy-Item -LiteralPath $binary -Destination $OutFile
}
$code = (Get-Content "$PSScriptRoot/site/install.ps1" -Raw).TrimEnd()
$install = [scriptblock]::Create($code + ' -Portable $fixture')
try {
    & $install
    & $install
    if ((& "$fixture/iris-arc.exe" --version) -ne 'iris-arc 2.0.1') { throw 'Version' }
    $expected = '0' * 64
    try { & $install; throw 'Accepted corrupted download' }
    catch { if ($_.Exception.Message -ne 'Checksum mismatch') { throw } }
    if ((Get-FileHash "$fixture/iris-arc.exe").Hash -ne (Get-FileHash $binary).Hash) { throw 'Lost prior version' }
    'Install, upgrade and rejection passed'
} finally { $env:Path = $original }
