& {
    param([string]$Portable)
    $ErrorActionPreference = 'Stop'
    if ([Environment]::OSVersion.Platform -ne 'Win32NT' -or [Environment]::GetEnvironmentVariable('PROCESSOR_ARCHITECTURE') -ne 'AMD64') { throw 'Windows x64 required' }
    if (!$Portable -and ($env:LOCALAPPDATA -match '[\\/]Packages[\\/].+[\\/]LocalCache([\\/]|$)' -or $env:APPX_PACKAGE_FAMILY_NAME)) {
        throw 'Virtualized app storage detected. Open PowerShell from Windows Start and rerun the install command.'
    }
    $null = Get-Command git -CommandType Application -ErrorAction Stop
    $base = 'https://github.com/jkd-1142/iris-arc/releases/download/v2.1.1'
    $name = 'iris-arc-windows-x64.exe'
    $dir = if ($Portable) { $Portable } else { Join-Path $env:LOCALAPPDATA 'IrisArc\bin' }
    $null = New-Item -ItemType Directory -Force -Path $dir
    $file = Join-Path $dir 'iris-arc.exe'
    $temp = Join-Path $dir ([guid]::NewGuid().ToString()+'.exe')
    try {
        $hash = (Invoke-RestMethod "$base/$name.sha256" -UseBasicParsing).Trim()
        if ($hash -notmatch '^[0-9a-fA-F]{64}$') { throw 'Invalid checksum' }
        Invoke-WebRequest "$base/$name" -UseBasicParsing -OutFile $temp
        if ((Get-FileHash -LiteralPath $temp -Algorithm SHA256).Hash -ne $hash) { throw 'Checksum mismatch' }
        if ((& $temp --version) -ne 'iris-arc 2.1.1') { throw 'Unexpected version' }
        if (Test-Path -LiteralPath $file) { [IO.File]::Replace($temp,$file,($file+'.previous')) }
        else { [IO.File]::Move($temp,$file) }
        $userPath = [Environment]::GetEnvironmentVariable('Path','User')
        if (!$Portable -and $dir -notin ($userPath -split ';')) { [Environment]::SetEnvironmentVariable('Path',("$dir;"+$userPath).TrimEnd(';'),'User') }
        if ($dir -notin ($env:Path -split ';')) { $env:Path = "$dir;$env:Path" }
        & $file --version
        # Ask who may be called. A cancelled or failed setup keeps the installed program.
        if (!$Portable -and $env:IRIS_ARC_NO_SETUP -ne '1') {
            $later = 'iris-arc is installed. Run "iris-arc setup" when you want to choose which AI CLIs it may call.'
            try {
                if (((& $file --help) -join "`n") -match 'iris-arc setup') {
                    & $file setup | Out-Null
                    if ($LASTEXITCODE -ne 0) { Write-Host $later }
                }
            } catch { Write-Host $later }
            $global:LASTEXITCODE = 0
        }
    } finally { if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp } }
}



