param([string]$Artifacts)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$builds=[ordered]@{
 'windows-x64.exe'='target/release/relaykit.exe'
 'linux-x64'='target/x86_64-unknown-linux-musl/release/relaykit'
 'linux-arm64'='target/aarch64-unknown-linux-musl/release/relaykit'
 'macos-x64'='target/x86_64-apple-darwin/release/relaykit'
 'macos-arm64'='target/aarch64-apple-darwin/release/relaykit'
}
if ($Artifacts) {
 $builds=[ordered]@{
  'windows-x64.exe'="$Artifacts/iris-windows-latest/relaykit.exe"
  'linux-x64'="$Artifacts/iris-ubuntu-latest/relaykit"
  'linux-arm64'="$Artifacts/iris-ubuntu-24.04-arm/relaykit"
  'macos-x64'="$Artifacts/iris-macos-15-intel/relaykit"
  'macos-arm64'="$Artifacts/iris-macos-15/relaykit"
 }
}
$files=@('.gitignore','.gitattributes','README.md','Cargo.toml','Cargo.lock','test-install.ps1','test-install.sh','release-rust.ps1','.github/workflows/native.yml','src/skills/auto-complete/SKILL.md','native/common.rs','native/integration.rs','native/main.rs','native/meta.rs','native/work.rs','native/local.rs','native/review.rs','native/missing.rs','native/tests/workflow.rs')
$web=@('app.js','index.html','checks.json','style.css','config.js','mark.svg','install.ps1','install.sh')
$files+=@($web|ForEach-Object {"site/$_"})
function Assert-PublicFile([string]$Path) {
    $item=Get-Item -LiteralPath $Path
    if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $item.Length -lt 1) {throw "Invalid input $Path"}
    $bytes=[IO.File]::ReadAllBytes($item.FullName)
    $raw=[Text.Encoding]::Latin1.GetString($bytes).Replace([string][char]0,'')
    foreach($value in @($env:USERPROFILE,$PSScriptRoot,$env:COMPUTERNAME)) {
        if($value -and $value.Length -gt 5 -and $raw.Replace('\','/').Contains($value.Replace('\','/'),[StringComparison]::OrdinalIgnoreCase)){throw "Private path or host in $Path"}
    }
    if($raw -match '(?i)[a-z]:[\\/]+Users[\\/]+|/Use[r]s/[^/ ]+/|-----BEGIN [A-Z ]*PRIVATE KEY-----|gh[pousr]_[a-z0-9]{30,}|sk-[a-z0-9][a-z0-9_-]{29,}|github_pat_[a-z0-9_]{40,}'){throw "Private content in $Path"}
}
foreach($f in ($files + @($builds.Values))){Assert-PublicFile $f}
$base='dist/rust'
$stage=Join-Path $base ([guid]::NewGuid().ToString())
$null=New-Item -Path $stage -ItemType Directory -Force
$src=Join-Path $stage 'relaykit-source.zip'
$zip=[IO.Compression.ZipFile]::Open($src,'Create')
try {
    foreach($f in $files){$null=[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,(Resolve-Path -LiteralPath $f).Path,$f)}
} finally { $zip.Dispose() }
foreach($f in $web){Copy-Item -LiteralPath "site/$f" -Destination $stage}
foreach($target in $builds.Keys){
    $out=Join-Path $stage "relaykit-$target"
    Copy-Item -LiteralPath $builds[$target] -Destination $out
    $sum=(Get-FileHash -LiteralPath $out -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$out.sha256",$sum)
}
$lines=Get-ChildItem -LiteralPath $stage -File | Sort-Object Name | ForEach-Object { (Get-FileHash -LiteralPath $_.FullName).Hash.ToLowerInvariant()+'  '+$_.Name }
[IO.File]::WriteAllLines((Join-Path (Resolve-Path $stage).Path 'SHA256SUMS.txt'),[string[]]$lines)
$archive=Join-Path $base 'relaykit-hosting.zip'
$built="$stage.zip"
[IO.Compression.ZipFile]::CreateFromDirectory((Resolve-Path $stage).Path,(Join-Path $PSScriptRoot $built))
Copy-Item -LiteralPath $src -Destination $base -Force
Copy-Item -LiteralPath $built -Destination $archive -Force
"Hosting $archive. Source $base/relaykit-source.zip. Files $($files.Count) source and $($lines.Count+1) web."






