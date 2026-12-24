# Downloads sherpa-onnx and the Supertonic 3 voices into supertonic/, checking each against a
# known hash. Run once. Then write engine = "supertonic" under the voice of a persona in pulse.toml.
# The program is Apache-2.0. The voices are OpenRAIL-M: free, also to earn money with, but its
# Attachment A forbids some uses. Tell viewers that the voice is made by a machine.
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$from = "https://github.com/k2-fsa/sherpa-onnx/releases/download"
$files = @(
    @("$from/v1.13.8/sherpa-onnx-v1.13.8-win-x64-shared-MT-Release-lib.tar.bz2", "b8eedf41bd6d3779218887b48367bb7a3ece5aaa7667f01f69ee823a12b0a9e7"),
    @("$from/tts-models/sherpa-onnx-supertonic-3-tts-int8-2026-05-11.tar.bz2", "82fa96f91c4ef8abaae3a14a3f4153facf88bed821d1f7331cec2700f432c427")
)
$dir = (New-Item -ItemType Directory -Force (Join-Path $PSScriptRoot "supertonic")).FullName
foreach ($entry in $files) {
    $url, $hash = $entry
    $file = Join-Path $dir ($url -split "/")[-1]
    Write-Host "downloading $(Split-Path $file -Leaf)"
    Invoke-WebRequest $url -OutFile $file -UseBasicParsing
    if ((Get-FileHash $file).Hash -ne $hash) {
        Remove-Item $file
        throw "$file is not the expected file; nothing was installed from it"
    }
    # Windows' own tar, whatever else is on the PATH.
    & "$env:SystemRoot\System32\tar.exe" -xf $file -C $dir
    if ($LASTEXITCODE -ne 0) { throw "cannot unpack $file" }
    Remove-Item $file
}
Write-Host "ready: $dir"
