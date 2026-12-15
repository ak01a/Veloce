param([switch]$Smoke,[string]$OutputFile='Veloce.exe')
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    if (Test-Path '.tools\cargo\bin\cargo.exe') {
        $env:CARGO_HOME = "$PSScriptRoot\.tools\cargo"
        $env:RUSTUP_HOME = "$PSScriptRoot\.tools\rustup"
        $env:Path = "$env:CARGO_HOME\bin;$PSScriptRoot\.tools\w64devkit\bin;$PSScriptRoot\.tools\mingw\bin;$env:Path"
        $env:CC = 'gcc'
        # Use LLD for Windows raw-dylib imports. Resolve the native dialog's
        # stat helpers after the bundled Rust runtime, never ahead of it.
        $link = @('-C', "linker=$PSScriptRoot\.tools\mingw\bin\clang.exe",
                  '-C', 'link-arg=-fuse-ld=lld',
                  '-C', "link-arg=$PSScriptRoot\.tools\w64devkit\lib\libmsvcrt.a",
                  '-C', "link-arg=$PSScriptRoot\.tools\w64devkit\lib\libmingwex.a")
        $features = @()
        if ($Smoke) { $features = @('--features','smoke') }
        cargo rustc --release --locked -j 4 @features -- @link
        if ($LASTEXITCODE) { throw 'Compilation failed' }
        $messages = cargo rustc --release --locked --tests --message-format=json-render-diagnostics -j 4 -- @link
        if ($LASTEXITCODE) { throw 'Tests failed to compile' }
        $test = $messages | ConvertFrom-Json | Where-Object executable | Select-Object -Last 1 -ExpandProperty executable
        & $test
    } else {
        cargo build --release --locked -j 4
        if ($LASTEXITCODE) { throw 'Compilation failed' }
        cargo test --release --locked -j 4
    }
    if ($LASTEXITCODE) { throw 'Tests failed' }
    if (-not $Smoke) { Copy-Item -LiteralPath 'target\release\veloce.exe' -Destination $OutputFile -Force }
} finally { Pop-Location }
