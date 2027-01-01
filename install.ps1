# Instala Vampire en Windows / Installs Vampire on Windows:
#
#   irm https://raw.githubusercontent.com/sisinoirtech/vampire/main/install.ps1 | iex
#
# Todo queda en %LOCALAPPDATA%\vampire. Para quitarlo basta con borrar esa carpeta.
# Everything goes into %LOCALAPPDATA%\vampire. To uninstall, delete that folder.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor 3072
    $from = if ($env:VAMPIRE_FROM) { $env:VAMPIRE_FROM } else { 'https://github.com/sisinoirtech/vampire/releases/latest/download' }
    $home_ = if ($env:VAMPIRE_HOME) { $env:VAMPIRE_HOME } else { "$env:LOCALAPPDATA\vampire" }
    $cpu = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64' -or $env:PROCESSOR_ARCHITEW6432 -eq 'ARM64') { 'arm64' } else { 'x64' }
    $file = "vampire-windows-$cpu.zip"
    $work = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid())
    New-Item -ItemType Directory $work | Out-Null
    try {
        Write-Host "Bajando Vampire para windows-$cpu..."
        foreach ($f in $file, 'SHA256SUMS') {
            if (Test-Path "$from\$f") { Copy-Item "$from\$f" "$work\$f" } else { Invoke-WebRequest -UseBasicParsing "$from/$f" -OutFile "$work\$f" }
        }
        $want = Get-Content "$work\SHA256SUMS" | Where-Object { $_ -match "[ *]$([regex]::Escape($file))$" } | ForEach-Object { ($_ -split ' ')[0] }
        if (-not $want -or $want -ne (Get-FileHash "$work\$file" -Algorithm SHA256).Hash) { throw 'lo que llegó no es lo esperado; prueba otra vez' }
        New-Item -ItemType Directory -Force $home_ | Out-Null
        Expand-Archive -Force "$work\$file" $home_
    } finally {
        Remove-Item -Recurse -Force $work
    }
    $bin = "$home_\bin"
    # En los equipos ARM hace falta un compilador de C: si no hay, trae uno.
    if ($cpu -eq 'arm64' -and -not (Get-Command gcc, clang -ErrorAction SilentlyContinue)) {
        & "$bin\vampire.exe" setup
        if ($LASTEXITCODE) { throw 'no se pudo traer el compilador de C' }
    }
    $path = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (($path -split ';') -notcontains $bin) {
        [Environment]::SetEnvironmentVariable('Path', (@($path, $bin) | Where-Object { $_ }) -join ';', 'User')
    }
    if (($env:Path -split ';') -notcontains $bin) { $env:Path += ";$bin" }
    Write-Host ''
    & "$bin\vampire.exe" --version
    Write-Host "Listo. Prueba:`n`n    vampire new juego; cd juego; vampire live"
}
