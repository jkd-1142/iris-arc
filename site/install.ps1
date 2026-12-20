& {
    param([string]$Portable)
    $ErrorActionPreference = 'Stop'
    if ([Environment]::OSVersion.Platform -ne 'Win32NT' -or [Environment]::GetEnvironmentVariable('PROCESSOR_ARCHITECTURE') -ne 'AMD64') { throw 'Windows x64 required' }
    $null = Get-Command git -CommandType Application -ErrorAction Stop
    $base = 'https://jkd1142.site'
    $name = 'relaykit-windows-x64.exe'
    $dir = if ($Portable) { $Portable } else { Join-Path $env:LOCALAPPDATA 'RelayKit\bin' }
    $null = New-Item -ItemType Directory -Force -Path $dir
    $file = Join-Path $dir 'relaykit.exe'
    $temp = Join-Path $dir ([guid]::NewGuid().ToString()+'.exe')
    try {
        $hash = (Invoke-RestMethod "$base/$name.sha256" -UseBasicParsing).Trim()
        if ($hash -notmatch '^[0-9a-fA-F]{64}$') { throw 'Invalid checksum' }
        Invoke-WebRequest "$base/$name" -UseBasicParsing -OutFile $temp
        if ((Get-FileHash -LiteralPath $temp -Algorithm SHA256).Hash -ne $hash) { throw 'Checksum mismatch' }
        if ((& $temp --version) -ne 'relaykit 2.0.0-rc.1') { throw 'Unexpected version' }
        if (Test-Path -LiteralPath $file) { [IO.File]::Replace($temp,$file,($file+'.previous')) }
        else { [IO.File]::Move($temp,$file) }
        $userPath = [Environment]::GetEnvironmentVariable('Path','User')
        if (!$Portable -and $dir -notin ($userPath -split ';')) { [Environment]::SetEnvironmentVariable('Path',("$dir;"+$userPath).TrimEnd(';'),'User') }
        if ($dir -notin ($env:Path -split ';')) { $env:Path = "$dir;$env:Path" }
        & $file --version
    } finally { if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp } }
}

