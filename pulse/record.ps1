# Push to talk: records the default microphone while a key is held and prints "held " and the
# path of one WAV file per press. "held " means that it was said to a persona, so it needs no
# name. This only records. [mic] transcribe turns the file into text.
param([string]$Key = "F9")
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -Namespace Pulse -Name Win -MemberDefinition @'
[DllImport("user32.dll")] public static extern short GetAsyncKeyState(int key);
[DllImport("winmm.dll", CharSet = CharSet.Unicode)] public static extern int mciSendString(string command, System.Text.StringBuilder reply, int length, System.IntPtr callback);
'@

function Invoke-Mci([string]$command) {
    $code = [Pulse.Win]::mciSendString($command, $null, 0, [IntPtr]::Zero)
    if ($code -ne 0) { throw "the microphone refused '$command' (error $code)" }
}

$code = [int][System.Windows.Forms.Keys]$Key
function Test-Held { ([Pulse.Win]::GetAsyncKeyState($code) -band 0x8000) -ne 0 }
$dir = New-Item -ItemType Directory -Force (Join-Path $PSScriptRoot "cache\mic")
# The hub holds our input open. When it closes, the hub is gone and so are we.
$closed = [Console]::OpenStandardInput().ReadAsync((New-Object byte[] 1), 0, 1)
[Console]::Error.WriteLine("hold $Key and speak")
while (-not $closed.IsCompleted) {
    if (Test-Held) {
        Invoke-Mci "open new type waveaudio alias mic"
        try {
            Invoke-Mci "set mic bitspersample 16 channels 1 samplespersec 16000 bytespersec 32000 alignment 2"
            Invoke-Mci "record mic"
            $held = [System.Diagnostics.Stopwatch]::StartNew()
            while ((Test-Held) -and -not $closed.IsCompleted) { Start-Sleep -Milliseconds 30 }
            Invoke-Mci "stop mic"
            # A tap is not speech.
            if ($held.ElapsedMilliseconds -ge 300) {
                $file = Join-Path $dir "$([DateTime]::Now.Ticks).wav"
                Invoke-Mci "save mic `"$file`""
                [Console]::Out.WriteLine("held $file")
                [Console]::Out.Flush()
            }
        } finally {
            Invoke-Mci "close mic"
        }
    }
    Start-Sleep -Milliseconds 30
}
