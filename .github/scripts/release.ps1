param([string]$Artifacts)
$ErrorActionPreference='Stop'
$root = (Resolve-Path "$PSScriptRoot/../..").Path
Set-Location $root
$builds=[ordered]@{
 'windows-x64.exe'='target/release/iris-arc.exe'
 'linux-x64'='target/x86_64-unknown-linux-musl/release/iris-arc'
 'linux-arm64'='target/aarch64-unknown-linux-musl/release/iris-arc'
 'macos-x64'='target/x86_64-apple-darwin/release/iris-arc'
 'macos-arm64'='target/aarch64-apple-darwin/release/iris-arc'
}
if ($Artifacts) {
 $builds=[ordered]@{
  'windows-x64.exe'="$Artifacts/iris-windows-latest/iris-arc.exe"
  'linux-x64'="$Artifacts/iris-ubuntu-latest/iris-arc"
  'linux-arm64'="$Artifacts/iris-ubuntu-24.04-arm/iris-arc"
  'macos-x64'="$Artifacts/iris-macos-15-intel/iris-arc"
  'macos-arm64'="$Artifacts/iris-macos-15/iris-arc"
 }
}
$files=@('.gitignore','.gitattributes','README.md','README.vi.md','LICENSE','NOTICE','THIRD-PARTY.md','README.zh-TW.md','Cargo.toml','Cargo.lock','.github/scripts/release.ps1','.github/workflows/native.yml','.github/workflows/install.yml','src/skills/auto-complete/SKILL.md','native/common.rs','native/integration.rs','native/main.rs','native/meta.rs','native/work.rs','native/proposal.rs','native/local.rs','native/review.rs','native/missing.rs','native/delegate.rs','native/setup.rs','native/tests/workflow.rs','native/tests/delegate.rs','native/tests/fakecli.rs')
$web=@('arc.svg','demo-en.gif','demo-vi.gif','demo-zh-TW.gif','handoff-en.svg','handoff-vi.svg','handoff-zh-TW.svg','index.html','install.ps1','install.sh')
$files+=@($web|ForEach-Object {"site/$_"})
function Assert-PublicFile([string]$Path) {
    $item=Get-Item -LiteralPath $Path
    if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $item.Length -lt 1) {throw "Invalid input $Path"}
    $bytes=[IO.File]::ReadAllBytes($item.FullName)
    $raw=[Text.Encoding]::Latin1.GetString($bytes).Replace([string][char]0,'')
    foreach($value in @($env:USERPROFILE,$root,$env:COMPUTERNAME)) {
        if($value -and $value.Length -gt 5 -and $raw.Replace('\','/').Contains($value.Replace('\','/'),[StringComparison]::OrdinalIgnoreCase)){throw "Private path or host in $Path"}
    }
    if($raw -match '(?i)[a-z]:[\\/]+Users[\\/]+|/Use[r]s/[^/ ]+/|-----BEGIN [A-Z ]*PRIVATE KEY-----|gh[pousr]_[a-z0-9]{30,}|sk-[a-z0-9][a-z0-9_-]{29,}|github_pat_[a-z0-9_]{40,}'){throw "Private content in $Path"}
}
foreach($f in ($files + @($builds.Values))){Assert-PublicFile $f}
$base=Join-Path $root 'dist/rust'
$stage=Join-Path $base ([guid]::NewGuid().ToString())
$null=New-Item -Path $stage -ItemType Directory -Force
$src=Join-Path $stage 'iris-arc-source.zip'
$zip=[IO.Compression.ZipFile]::Open($src,'Create')
try {
    foreach($f in $files){$null=[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,(Resolve-Path -LiteralPath $f).Path,$f)}
} finally { $zip.Dispose() }
foreach($f in @("install.ps1","install.sh")){Copy-Item -LiteralPath "site/$f" -Destination $stage}
foreach($target in $builds.Keys){
    $out=Join-Path $stage "iris-arc-$target"
    Copy-Item -LiteralPath $builds[$target] -Destination $out
    $sum=(Get-FileHash -LiteralPath $out -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$out.sha256",$sum)
}
$lines=Get-ChildItem -LiteralPath $stage -File | Sort-Object Name | ForEach-Object { (Get-FileHash -LiteralPath $_.FullName).Hash.ToLowerInvariant()+'  '+$_.Name }
[IO.File]::WriteAllLines((Join-Path (Resolve-Path $stage).Path 'SHA256SUMS.txt'),[string[]]$lines)
Copy-Item -LiteralPath $src -Destination $base -Force
Copy-Item -LiteralPath site/index.html -Destination $base -Force
"Website $base/index.html. GitHub assets $stage"
