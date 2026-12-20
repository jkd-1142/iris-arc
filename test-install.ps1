$ErrorActionPreference = 'Stop'
$fixture = Join-Path $PSScriptRoot ('target\install test ' + [guid]::NewGuid())
$binary = Join-Path $PSScriptRoot 'target\release\relaykit.exe'
$expected = (Get-FileHash -LiteralPath $binary).Hash
$original = $env:Path
function Invoke-RestMethod {
    param([string]$Uri,[switch]$UseBasicParsing)
    if ($Uri -ne 'https://jkd1142.site/relaykit-windows-x64.exe.sha256') { throw 'Wrong checksum URL' }
    return $expected
}
function Invoke-WebRequest {
    param([string]$Uri,[switch]$UseBasicParsing,[string]$OutFile)
    if ($Uri -ne 'https://jkd1142.site/relaykit-windows-x64.exe') { throw 'Wrong binary URL' }
    Copy-Item -LiteralPath $binary -Destination $OutFile
}
$code = (Get-Content "$PSScriptRoot/site/install.ps1" -Raw).TrimEnd()
$install = [scriptblock]::Create($code + ' -Portable $fixture')
try {
    & $install
    & $install
    if ((& "$fixture/relaykit.exe" --version) -ne 'relaykit 2.0.0-rc.1') { throw 'Version' }
    $expected = '0' * 64
    try { & $install; throw 'Accepted corrupted download' }
    catch { if ($_.Exception.Message -ne 'Checksum mismatch') { throw } }
    if ((Get-FileHash "$fixture/relaykit.exe").Hash -ne (Get-FileHash $binary).Hash) { throw 'Lost prior version' }
    'Install, upgrade and rejection passed'
} finally { $env:Path = $original }
