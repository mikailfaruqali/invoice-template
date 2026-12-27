param (
    [string]$Tag = "dev"
)

$ErrorActionPreference = "Stop"

$EngineDir = $PSScriptRoot
$DistDir = Join-Path $EngineDir "..\dist"
$TargetDir = Join-Path $EngineDir "target"
$ToolsDir = Join-Path $TargetDir "tools"
$Tar = Join-Path $env:SystemRoot "System32\tar.exe"

$CrossTargets = @(
    "x86_64-unknown-linux-musl",
    "aarch64-unknown-linux-musl",
    "x86_64-apple-darwin",
    "aarch64-apple-darwin"
)
$WindowsTarget = "x86_64-pc-windows-msvc"

# Windows on ARM runs the amd64 program, so both archives hold the same file.
$Archives = @(
    @{ Name = "invoice-pdf_linux_amd64.tar.gz";  Target = "x86_64-unknown-linux-musl";  Binary = "invoice-pdf" },
    @{ Name = "invoice-pdf_linux_arm64.tar.gz";  Target = "aarch64-unknown-linux-musl"; Binary = "invoice-pdf" },
    @{ Name = "invoice-pdf_darwin_amd64.tar.gz"; Target = "x86_64-apple-darwin";        Binary = "invoice-pdf" },
    @{ Name = "invoice-pdf_darwin_arm64.tar.gz"; Target = "aarch64-apple-darwin";       Binary = "invoice-pdf" },
    @{ Name = "invoice-pdf_windows_amd64.zip";   Target = $WindowsTarget;               Binary = "invoice-pdf.exe" },
    @{ Name = "invoice-pdf_windows_arm64.zip";   Target = $WindowsTarget;               Binary = "invoice-pdf.exe" }
)

function Invoke-Checked {
    param ([string]$Step, [scriptblock]$Command)

    Write-Host "--> $Step" -ForegroundColor Yellow
    & $Command
    if ($LASTEXITCODE -ne 0) { throw "$Step failed" }
}

$previousPath = $env:PATH

Push-Location $EngineDir
try {
    $python = Join-Path $ToolsDir "Scripts\python.exe"
    if (-not (Test-Path (Join-Path $ToolsDir "Scripts\cargo-zigbuild.exe"))) {
        Invoke-Checked "Preparing the build tools" { python -m venv $ToolsDir }
        Invoke-Checked "Downloading Zig" { & $python -m pip install --quiet --disable-pip-version-check cargo-zigbuild==0.25.0 ziglang==0.17.1 }
    }

    $env:PATH = "$(Join-Path $ToolsDir 'Scripts');$previousPath"
    $env:CARGO_ZIGBUILD_ZIG_PATH = Join-Path $ToolsDir "Scripts\python-zig.exe"
    $env:CARGO_TARGET_DIR = $TargetDir
    $env:INVOICE_PDF_VERSION = $Tag

    Invoke-Checked "Adding the Rust targets" { rustup target add @CrossTargets $WindowsTarget }
    Invoke-Checked "Building for Windows" { cargo build --release --locked --target $WindowsTarget }
    Invoke-Checked "Building for Linux and macOS" { cargo zigbuild --release --locked @($CrossTargets | ForEach-Object { "--target"; $_ }) }

    if (Test-Path $DistDir) {
        Remove-Item -Recurse -Force $DistDir
    }
    New-Item -ItemType Directory -Path $DistDir | Out-Null

    foreach ($archive in $Archives) {
        $output = Join-Path $DistDir $archive.Name
        $source = Join-Path $TargetDir "$($archive.Target)\release"
        Invoke-Checked "Packing $($archive.Name)" { & $Tar -a -cf $output -C $source $archive.Binary }
    }
}
finally {
    Pop-Location
    $env:PATH = $previousPath
    Remove-Item Env:\CARGO_ZIGBUILD_ZIG_PATH, Env:\CARGO_TARGET_DIR, Env:\INVOICE_PDF_VERSION -ErrorAction SilentlyContinue
}

Get-ChildItem $DistDir | Select-Object Name, Length | Format-Table -AutoSize
Write-Host "Upload with: gh release upload $Tag dist/*" -ForegroundColor Gray
