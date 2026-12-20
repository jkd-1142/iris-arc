& {
    param([string]$Portable)
    $ErrorActionPreference = 'Stop'
    if ([Environment]::OSVersion.Platform -ne 'Win32NT' -or [Environment]::GetEnvironmentVariable('PROCESSOR_ARCHITECTURE') -ne 'AMD64') { throw 'Windows x64 required' }
    $null = Get-Command git -CommandType Application -ErrorAction Stop
    $privateRelease = $false; $base = 'https://github.com/jkd-1142/iris-arc/releases/download/v2.0.0'
    $name = 'iris-arc-windows-x64.exe'
    $dir = if ($Portable) { $Portable } else { Join-Path $env:LOCALAPPDATA 'IrisArc\bin' }
    $null = New-Item -ItemType Directory -Force -Path $dir
    $file = Join-Path $dir 'iris-arc.exe'
    $temp = Join-Path $dir ([guid]::NewGuid().ToString()+'.exe')
    try {
        try { $hash = (Invoke-RestMethod "$base/$name.sha256" -UseBasicParsing).Trim() }
        catch {
            $hash = gh release download v2.0.0 -R jkd-1142/iris-arc -p "$name.sha256" -O -
            if ($LASTEXITCODE) { throw 'GitHub release access required' }
            $privateRelease = $true
        }
        if ($hash -notmatch '^[0-9a-fA-F]{64}$') { throw 'Invalid checksum' }
        if ($privateRelease) { gh release download v2.0.0 -R jkd-1142/iris-arc -p $name -O $temp; if ($LASTEXITCODE) { throw "GitHub download failed" } } else { Invoke-WebRequest "$base/$name" -UseBasicParsing -OutFile $temp }
        if ((Get-FileHash -LiteralPath $temp -Algorithm SHA256).Hash -ne $hash) { throw 'Checksum mismatch' }
        if ((& $temp --version) -ne 'iris-arc 2.0.0') { throw 'Unexpected version' }
        if (Test-Path -LiteralPath $file) { [IO.File]::Replace($temp,$file,($file+'.previous')) }
        else { [IO.File]::Move($temp,$file) }
        $userPath = [Environment]::GetEnvironmentVariable('Path','User')
        if (!$Portable -and $dir -notin ($userPath -split ';')) { [Environment]::SetEnvironmentVariable('Path',("$dir;"+$userPath).TrimEnd(';'),'User') }
        if ($dir -notin ($env:Path -split ';')) { $env:Path = "$dir;$env:Path" }
        & $file --version
    } finally { if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp } }
}


