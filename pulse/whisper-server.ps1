# Keeps whisper.cpp loaded, so that captions can follow speech. Run setup-whisper.ps1 first.
# [mic] server in pulse.toml starts this, and [mic] listen sends it what you say. It only answers
# programs on this computer.
param(
    # "auto" is the graphics card if setup-whisper.ps1 got the build for it.
    [ValidateSet("auto", "gpu", "cpu")][string]$Device = "auto",
    # "turbo" hears best and needs the graphics card. "base" is for the processor. "small" hears
    # better than it, but is too slow there for live captions.
    [ValidateSet("", "base", "small", "turbo")][string]$Model = "",
    # The one spoken most, like "es" or "en", is faster than "auto", which works it out each time.
    [string]$Language = "auto",
    # Teaches it the spelling of names.
    [string]$Prompt = "Hey Ene, how are you? Ene, clear chat.",
    # On the processor, more is faster and leaves less for a game.
    [ValidateRange(1, 64)][int]$Threads = 4,
    [int]$Port = 7790
)
$ErrorActionPreference = "Stop"
$dir = Join-Path $PSScriptRoot "whisper"
if ($Device -eq "auto") { $Device = if (Test-Path (Join-Path $dir "cuda")) { "gpu" } else { "cpu" } }
if (-not $Model) { $Model = if ($Device -eq "gpu") { "turbo" } else { "base" } }
$exe = Join-Path $dir $(if ($Device -eq "gpu") { "cuda\Release\whisper-server.exe" } else { "Release\whisper-server.exe" })
$weights = Join-Path $dir $(if ($Model -eq "turbo") { "ggml-large-v3-turbo-q5_0.bin" } else { "ggml-$Model.bin" })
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
# On the processor, half the usual audio context is twice as fast, and 15 seconds are more than one
# phrase. It loses words of a longer one, so the graphics card gets all of it.
$context = if ($Device -eq "gpu") { "" } else { "-ac 768" }
# Without the times of words (-nt) it stops at the first pause and loses the rest.
$options = "-m `"$weights`" -t $Threads $context -l $Language -sns --vad -vm `"$detector`" --prompt `"$($Prompt -replace '"', '')`" --port $Port"
# Its own hidden window, because it prints what it hears.
$server = Start-Process $exe $options -WindowStyle Hidden -PassThru
if (-not [Pulse.Job]::Tie($server.Handle)) { $server.Kill(); throw "cannot tie whisper-server to this program" }
# Its voice detector stays on the processor, and took seconds when a game had all of that. With the
# card it needs little, so it goes first. Without the card it needs too much for that.
if ($Device -eq "gpu") { $server.PriorityClass = "AboveNormal" }
while (-not $closed.IsCompleted) {
    if ($server.HasExited) { throw "whisper-server stopped, is port $Port in use?" }
    Start-Sleep -Milliseconds 200
}
$server.Kill()
