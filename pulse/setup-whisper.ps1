# Downloads whisper.cpp, a model and a voice detector into whisper/, checking each against a
# known hash. The detector keeps noise from being turned into words.
# With an NVIDIA card it gets the build for that and the large model, 1.3 GB in all.
# Run once. Then set `server` and `listen` of [mic] in pulse.toml as docs/features/mic.md says.
param(
    # "auto" takes the graphics card if there is an NVIDIA one.
    [ValidateSet("auto", "gpu", "cpu")][string]$Device = "auto",
    # Without one, "turbo" for the graphics card and "base" for the processor.
    [ValidateSet("", "base", "small", "turbo")][string]$Model = ""
)
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$release = "b5907"
$hashes = @{
    "whisper-bin-x64.zip" = "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b"
    "whisper-bin-win-cuda-12.4.0-x64.zip" = "34f872ce724ca1ff0a4afca481853e5ee74250f8cb22153e499f953562846039"
    "ggml-large-v3-turbo-q5_0.bin" = "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2"
    "ggml-base.bin"       = "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe"
    "ggml-small.bin"      = "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b"
    "ggml-silero-v6.2.0.bin" = "2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987"
}
if ($Device -eq "auto") {
    $nvidia = Get-CimInstance Win32_VideoController | Where-Object { $_.Name -match "NVIDIA" }
    $Device = if ($nvidia) { "gpu" } else { "cpu" }
}
if (-not $Model) { $Model = if ($Device -eq "gpu") { "turbo" } else { "base" } }
$weights = if ($Model -eq "turbo") { "ggml-large-v3-turbo-q5_0.bin" } else { "ggml-$Model.bin" }
$dir = Join-Path $PSScriptRoot "whisper"
New-Item -ItemType Directory -Force $dir | Out-Null

function Get-Checked([string]$url, [string]$name) {
    $file = Join-Path $dir $name
    if (-not ((Test-Path $file) -and (Get-FileHash $file).Hash -eq $hashes[$name])) {
        Write-Host "downloading $name"
        Invoke-WebRequest $url -OutFile $file -UseBasicParsing
        if ((Get-FileHash $file).Hash -ne $hashes[$name]) {
            Remove-Item $file
            throw "$name is not the expected file; nothing was installed from it"
        }
    }
    $file
}

$build = if ($Device -eq "gpu") { "whisper-bin-win-cuda-12.4.0-x64.zip" } else { "whisper-bin-x64.zip" }
# Each build has its own folder, because whisper-server.ps1 takes the one for the card if it is there.
$programs = if ($Device -eq "gpu") { Join-Path $dir "cuda" } else { $dir }
$zip = Get-Checked "https://github.com/ggml-org/whisper.cpp/releases/download/$release/$build" $build
Expand-Archive $zip -DestinationPath $programs -Force
$file = Get-Checked "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/$weights" $weights
Get-Checked "https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v6.2.0.bin" "ggml-silero-v6.2.0.bin" | Out-Null
if ($Device -eq "gpu") {
    Write-Host "getting the graphics card ready, which can take a minute the first time"
    # The driver translates the program for a card that is newer than it, and keeps that.
    $bench = Start-Process (Join-Path $programs "Release\whisper-bench.exe") "-m `"$file`"" -WindowStyle Hidden -Wait -PassThru
    if ($bench.ExitCode -ne 0) { throw "whisper does not run on this graphics card. Update its driver, or run this with -Device cpu" }
}
Write-Host "ready: whisper on the $(if ($Device -eq "gpu") { "graphics card" } else { "processor" }) with $weights"
