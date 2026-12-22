# Keeps whisper.cpp loaded, so that a transcription takes half a second and captions can
# follow speech. Run setup-whisper.ps1 first. [mic] server in pulse.toml starts this, and
# [mic] transcribe sends it each recording. It only answers programs on this computer.
param(
    # "base", or "small", which hears better but is too slow for live captions.
    [string]$Model = "base",
    # The one spoken most, like "es" or "en", is faster than "auto", which works it out each time.
    [string]$Language = "auto",
    # Teaches it the spelling of names.
    [string]$Prompt = "Hey Ene, how are you? Ene, clear chat.",
    # More is faster, and leaves less for a game.
    [ValidateRange(1, 64)][int]$Threads = 4,
    [int]$Port = 7790
)
$ErrorActionPreference = "Stop"
$dir = Join-Path $PSScriptRoot "whisper"
$exe = Join-Path $dir "Release\whisper-server.exe"
$weights = Join-Path $dir "ggml-$Model.bin"
$detector = Join-Path $dir "ggml-silero-v6.2.0.bin"
foreach ($file in $exe, $weights, $detector) { if (-not (Test-Path $file)) { throw "$file is missing, run setup-whisper.ps1" } }

# Windows ends everything in a job when its last holder is gone, however we end.
Add-Type -Namespace Pulse -Name Job -MemberDefinition @'
[DllImport("kernel32.dll")] static extern IntPtr CreateJobObject(IntPtr security, string name);
[DllImport("kernel32.dll")] static extern bool SetInformationJobObject(IntPtr job, int kind, byte[] info, int size);
[DllImport("kernel32.dll")] static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);
public static bool Tie(IntPtr process) {
    byte[] limits = new byte[IntPtr.Size == 8 ? 144 : 112];
    BitConverter.GetBytes(0x2000).CopyTo(limits, 16);
    IntPtr job = CreateJobObject(IntPtr.Zero, null);
    return SetInformationJobObject(job, 9, limits, limits.Length) && AssignProcessToJobObject(job, process);
}
'@

# The hub holds our input open. When it closes, the hub is gone and so are we.
$closed = [Console]::OpenStandardInput().ReadAsync((New-Object byte[] 1), 0, 1)
# Half the usual audio context is 15 seconds, more than one phrase, and twice as fast.
$options = "-m `"$weights`" -t $Threads -ac 768 -l $Language -nt -sns --vad -vm `"$detector`" --prompt `"$($Prompt -replace '"', '')`" --port $Port"
# Its own hidden window, because it prints what it hears.
$server = Start-Process $exe $options -WindowStyle Hidden -PassThru
if (-not [Pulse.Job]::Tie($server.Handle)) { $server.Kill(); throw "cannot tie whisper-server to this program" }
while (-not $closed.IsCompleted) {
    if ($server.HasExited) { throw "whisper-server stopped, is port $Port in use?" }
    Start-Sleep -Milliseconds 200
}
$server.Kill()
