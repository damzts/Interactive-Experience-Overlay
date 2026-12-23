# The default voice: Windows' built-in speech. Reads the line from stdin, so chat text is
# never part of a command, and writes a WAV file.
# Any program with the same contract can replace it as `command` of a persona's voice in pulse.toml.
param(
    [Parameter(Mandatory)][string]$Out,
    [string]$Voice = "Microsoft Zira Desktop",
    [ValidateRange(-10, 10)][int]$Rate = 1
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Speech
$text = (New-Object System.IO.StreamReader([Console]::OpenStandardInput(), [System.Text.Encoding]::UTF8)).ReadToEnd()
$speech = New-Object System.Speech.Synthesis.SpeechSynthesizer
try {
    $speech.SelectVoice($Voice)
    $speech.Rate = $Rate
    $speech.SetOutputToWaveFile($Out)
    $speech.Speak($text)
} finally {
    $speech.Dispose()
}
