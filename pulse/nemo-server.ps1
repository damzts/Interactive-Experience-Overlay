# Keeps NVIDIA's NeMo-Speech.cpp loaded, to hear with -Hear and to speak with -Speak. Run setup-nemo.ps1
# first. The hub starts this for `engine = "nemo"` in pulse.toml, once for each device.
# It hears on -Port, where listen.ps1 sends what you say. It speaks on the port after that: a line as the body
# of a POST gives a WAV file, in the way of neural-voice.ps1. It only answers programs on this computer.
param(
    # "auto" is the graphics card if setup-nemo.ps1 got the build for it.
    [ValidateSet("auto", "gpu", "cpu")][string]$Device = "auto",
    [switch]$Hear,
    [switch]$Speak,
    [int]$Port = 7780
)
$ErrorActionPreference = "Stop"
if (-not ($Hear -or $Speak)) { throw "give it -Hear, -Speak or both" }
$dir = Join-Path $PSScriptRoot "nemo"
$builds = @{}
foreach ($build in "gpu", "cpu") {
    $exe = Get-ChildItem (Join-Path $dir $build) -Recurse -Filter "nemo-speech.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($exe) { $builds[$build] = $exe.FullName }
}
if ($Device -eq "auto") { $Device = if ($builds["gpu"]) { "gpu" } else { "cpu" } }
# The build for the card also runs on the processor.
$exe = if ($builds[$Device]) { $builds[$Device] } else { $builds["gpu"] }
if (-not $exe) { throw "NeMo for `"$Device`" is missing, run setup-nemo.ps1 -Device $Device" }

$options = "serve --host 127.0.0.1 --port $Port --no-ui --device $(if ($Device -eq "gpu") { "cuda:0" } else { "cpu" })"
function Add-Model([string]$option, [string]$name) {
    $path = Join-Path $dir $name
    if (-not (Test-Path $path)) { throw "$path is missing, run setup-nemo.ps1" }
    $script:options += " $option `"$path`""
}
if ($Hear) { Add-Model "--asr-model" "nemotron-3.5-asr-streaming-0.6b.q8_0.gguf" }
if ($Speak) {
    Add-Model "--tts-model" "magpie_tts_multilingual_357m.v2607.q8_0.gguf"
    Add-Model "--codec-model" "nemo_nano_codec_22khz_1.89kbps_21.5fps.decoder.f16.gguf"
    Add-Model "--tokenizer-dir" "tokenizer"
}
. (Join-Path $PSScriptRoot "job.ps1")
Add-Type -TypeDefinition (Get-Content -Raw (Join-Path $PSScriptRoot "voice-sound.cs"))

# The hub holds our input open. When it closes, the hub is gone and so are we.
$closed = [Console]::OpenStandardInput().ReadAsync((New-Object byte[] 1), 0, 1)
# In our window, so that the hub's shows why it cannot use the card.
$server = Start-Process $exe $options -NoNewWindow -PassThru
if (-not [Pulse.Job]::Tie($server.Handle)) { $server.Kill(); throw "cannot tie NeMo to this program" }

# What it answers, or null if that is an error, which is told.
function Invoke-Nemo([string]$path, [string]$json) {
    $request = [Net.WebRequest]::CreateHttp("http://127.0.0.1:$Port$path")
    $request.Proxy = $null
    # The hub waits 15 seconds for a line.
    $request.Timeout = $request.ReadWriteTimeout = 13000
    if ($json) {
        $body = [Text.Encoding]::UTF8.GetBytes($json)
        $request.Method, $request.ContentType, $request.ContentLength = "POST", "application/json", $body.Length
        $request.ServicePoint.Expect100Continue = $false
        $to = $request.GetRequestStream()
        $to.Write($body, 0, $body.Length)
        $to.Close()
    }
    $response = $request.GetResponse()
    try {
        $all = New-Object IO.MemoryStream
        $response.GetResponseStream().CopyTo($all)
        , $all.ToArray()
    } finally { $response.Close() }
}

function Test-Gone { if ($server.HasExited) { throw "NeMo stopped. The reason is above, or port $Port is in use" } }

while (-not $closed.IsCompleted) {
    Test-Gone
    try { Invoke-Nemo "/ready" | Out-Null; break } catch { Start-Sleep -Milliseconds 200 }
}
if ($closed.IsCompleted) { $server.Kill(); return }
[Console]::Error.WriteLine("NeMo is ready on the $(if ($Device -eq "gpu") { "graphics card" } else { "processor" })")
if (-not $Speak) {
    while (-not $closed.IsCompleted) { Test-Gone; Start-Sleep -Milliseconds 200 }
    $server.Kill()
    return
}

$models = [Text.Encoding]::UTF8.GetString((Invoke-Nemo "/v1/models")) | ConvertFrom-Json
$voices = @($models.data | Where-Object { $_.capability -eq "speech" } | ForEach-Object { $_.voices })
[Console]::Error.WriteLine("its voices are $($voices -join ", ")")
$listener = New-Object System.Net.HttpListener
$listener.Prefixes.Add("http://localhost:$($Port + 1)/")
$listener.Start()
$missed = 0
while (-not $closed.IsCompleted) {
    $next = $listener.GetContextAsync()
    while (-not $next.Wait(200)) { if ($closed.IsCompleted) { $server.Kill(); return }; Test-Gone }
    $request, $response = $next.Result.Request, $next.Result.Response
    try {
        # A web page always says where it is from. None has business here.
        if ($request.Headers["Origin"] -or $request.HttpMethod -ne "POST" -or $request.ContentLength64 -gt 4096) { $response.StatusCode = 403; continue }
        $text = (New-Object IO.StreamReader($request.InputStream, [Text.Encoding]::UTF8)).ReadToEnd().Trim()
        $asked = $request.QueryString
        # A voice that it does not know would speak with another one.
        if ($asked["voice"] -and $voices -notcontains $asked["voice"]) {
            [Console]::Error.WriteLine("there is no voice $($asked["voice"]), use $($voices -join ", ")")
            # Not a 500, after which curl would ask again.
            $response.StatusCode = 400
            continue
        }
        $otherwise = if ($asked["language"]) { $asked["language"] } else { "es" }
        $language = if ([Pulse.Sound]::LanguageOf($text, $otherwise) -eq "en") { "en-US" } else { "es-ES" }
        $line = @{ input = $text; language = $language; response_format = "wav" }
        if ($asked["voice"]) { $line.voice = $asked["voice"] }
        [byte[]]$wav = Invoke-Nemo "/v1/audio/speech" ($line | ConvertTo-Json -Compress)
        $missed = 0
        $robot = [double]::Parse("0$($asked["robot"])", [Globalization.CultureInfo]::InvariantCulture)
        [Pulse.Sound]::Machine($wav, $robot)
        $response.ContentType = "audio/wav"
        $response.OutputStream.Write($wav, 0, $wav.Length)
    } catch {
        [Console]::Error.WriteLine("a line was not voiced: $_")
        $why = $_.Exception.GetBaseException()
        if ($why -is [Net.WebException] -and $why.Status -eq "Timeout") { $missed++ }
        try { $response.StatusCode = 500 } catch { }
    } finally {
        try { $response.Close() } catch { }
    }
    # The hub cannot see this while the mic still gets answers. It starts us again.
    if ($missed -ge 3) { $server.Kill(); throw "NeMo gave no voice three times in a row" }
}
$server.Kill()
