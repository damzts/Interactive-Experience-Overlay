# Downloads NVIDIA's NeMo-Speech.cpp and its models for hearing and speaking into nemo/, checking each
# against a known hash. With an NVIDIA card it gets the build for that, 1.7 GB in all, and otherwise the one
# for the processor, 1.2 GB. Run once. Then write engine = "nemo" under [mic] or under the voice of a persona.
# The program is Apache-2.0. The models have licences of NVIDIA, which their pages call ready for commercial
# use: huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b and magpie_tts_multilingual_357m.
param(
    # "auto" takes the graphics card if there is an NVIDIA one.
    [ValidateSet("auto", "gpu", "cpu")][string]$Device = "auto"
)
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

if ($Device -eq "auto") {
    $nvidia = Get-CimInstance Win32_VideoController | Where-Object { $_.Name -match "NVIDIA" }
    $Device = if ($nvidia) { "gpu" } else { "cpu" }
}
$dir = (New-Item -ItemType Directory -Force (Join-Path $PSScriptRoot "nemo")).FullName

function Assert-Hash([string]$file, [string]$hash) {
    if ((Get-FileHash $file).Hash -ne $hash) {
        Remove-Item $file
        throw "$file is not the expected file; nothing was installed from it"
    }
}

function Get-Checked([string]$url, [string]$hash) {
    $file = Join-Path $dir ($url -split "/")[-1]
    if (-not ((Test-Path $file) -and (Get-FileHash $file).Hash -eq $hash)) {
        Write-Host "downloading $(Split-Path $file -Leaf)"
        Invoke-WebRequest $url -OutFile $file -UseBasicParsing
        Assert-Hash $file $hash
    }
    $file
}

$version = "0.4.0"
$build, $hash = if ($Device -eq "gpu") { "cuda", "9f0bea4b64151d06b6205794abd1b57892a1ec1e2faefabc65e712c109bbcf8a" } else { "cpu", "4b63d229e79ac286db87f9363e319eba04054011c8b6b03db7efbfcaf2634918" }
$name = "nemo-speech-$version-windows-x86_64-$build"
$programs = Join-Path $dir $Device
if (-not (Test-Path (Join-Path $programs "$name\bin\nemo-speech.exe"))) {
    $zip = Get-Checked "https://github.com/NVIDIA/NeMo-Speech.cpp/releases/download/v$version/$name.zip" $hash
    # Each build has its own folder, because nemo-server.ps1 takes the one for the card if it is there.
    if (Test-Path $programs) { Remove-Item -Recurse -Force $programs }
    Expand-Archive $zip -DestinationPath $programs
    Remove-Item $zip
}

$models = "https://huggingface.co/nvidia"
# Not the older one that NeMo itself would download, which cannot be taught names.
Get-Checked "$models/nemotron-3.5-asr-streaming-0.6b/resolve/ea30d66debe3740a08b573244286791d423d6b3e/nemotron-3.5-asr-streaming-0.6b.q8_0.gguf" "3fc991d3badad7277c11030a7519832cddaf2057aafed6d4b25147e953a070b1" | Out-Null
$magpie = "$models/magpie_tts_multilingual_357m/resolve/446bff55e1fe3d3aa29c771574e7d2b0fa322990"
Get-Checked "$magpie/magpie_tts_multilingual_357m.v2607.q8_0.gguf" "318c8f8376a28d8fdf3ce99b67b268af843c5128367000245ae30a1398c50cf9" | Out-Null
Get-Checked "$models/nemo-nano-codec-22khz-1.89kbps-21.5fps/resolve/fc00890b604aa2de298d2641ffc6c5f6caf8c4d7/nemo_nano_codec_22khz_1.89kbps_21.5fps.decoder.f16.gguf" "cc86d36d821a27cdc1d4ef600a3e2b0dabe76e88fcc2a8652d9543134c07ef2d" | Out-Null

# How the voice reads words is only in the 1.5 GB archive of the whole model, before and after the weights.
# The second part has newer copies of some files of the first, so the order counts.
$tokenizer = Join-Path $dir "tokenizer"
if (-not (Test-Path $tokenizer)) {
    Write-Host "downloading the tokenizer"
    $unpacked = Join-Path $dir "tokenizer-part"
    if (Test-Path $unpacked) { Remove-Item -Recurse -Force $unpacked }
    New-Item -ItemType Directory $unpacked | Out-Null
    $parts = @(0, 20617727, "9baa487ca553655bf820d139b30929d2567ee44aa0eb887dc2af23fd77c935c1"), @(1459750400, 1470207999, "9557f841e131b19bc5db3135a46a6184df3400d2318cf70f2de78221036976b9")
    foreach ($part in $parts) {
        $from, $last, $hash = $part
        $file = Join-Path $dir "tokenizer.tar"
        $request = [Net.WebRequest]::CreateHttp("$magpie/magpie_tts_multilingual_357m.nemo")
        $request.AddRange([long]$from, [long]$last)
        $response = $request.GetResponse()
        $to = [IO.File]::Create($file)
        try { $response.GetResponseStream().CopyTo($to) } finally { $to.Close(); $response.Close() }
        Assert-Hash $file $hash
        # Windows' own tar, whatever else is on the PATH.
        & "$env:SystemRoot\System32\tar.exe" -xf $file -C $unpacked
        if ($LASTEXITCODE -ne 0) { throw "cannot unpack the tokenizer" }
        Remove-Item $file
    }
    # Only now, so that half of it is never taken for all of it.
    Move-Item $unpacked $tokenizer
}
Write-Host "ready: NeMo for the $(if ($Device -eq "gpu") { "graphics card" } else { "processor" })"
