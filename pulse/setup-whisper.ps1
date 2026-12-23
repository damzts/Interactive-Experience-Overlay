# Downloads whisper.cpp, a model and a voice detector into whisper/, checking each against a
# known hash. The detector keeps noise from being turned into words.
# Run once. Then set `server` and `transcribe` of [mic] in pulse.toml as docs/features/mic.md says.
param([ValidateSet("base", "small")][string]$Model = "base")
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$release = "b5907"
$hashes = @{
    "whisper-bin-x64.zip" = "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b"
    "ggml-base.bin"       = "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe"
    "ggml-small.bin"      = "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b"
    "ggml-silero-v6.2.0.bin" = "2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987"
}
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

$zip = Get-Checked "https://github.com/ggml-org/whisper.cpp/releases/download/$release/whisper-bin-x64.zip" "whisper-bin-x64.zip"
Expand-Archive $zip -DestinationPath $dir -Force
Get-Checked "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-$Model.bin" "ggml-$Model.bin" | Out-Null
Get-Checked "https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v6.2.0.bin" "ggml-silero-v6.2.0.bin" | Out-Null
$cli = Get-ChildItem $dir -Recurse -Filter whisper-cli.exe | Select-Object -First 1
Write-Host "ready: $($cli.FullName) with ggml-$Model.bin"
