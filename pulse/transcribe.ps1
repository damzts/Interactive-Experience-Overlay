# The default transcriber: Windows' built-in speech recognition. Takes a WAV file and
# prints what was said. Short commands are matched much better than free speech.
# Any program with the same contract can replace it under [mic] transcribe in pulse.toml.
param(
    [Parameter(Mandatory)][string]$Wav,
    # Below these, what was heard is thrown away. Free speech scores low even when right.
    [ValidateRange(0.0, 1.0)][double]$MinCommand = 0.6,
    [ValidateRange(0.0, 1.0)][double]$MinTalk = 0.1
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Speech
$engine = New-Object System.Speech.Recognition.SpeechRecognitionEngine([System.Globalization.CultureInfo]"en-US")
$phrases = [string[]]("shush", "be quiet", "stop talking", "clear chat", "clear the screen", "read chat", "chat recap")
$builder = New-Object System.Speech.Recognition.GrammarBuilder((New-Object System.Speech.Recognition.Choices($phrases)))
$builder.Culture = $engine.RecognizerInfo.Culture
$commands = New-Object System.Speech.Recognition.Grammar($builder)
$commands.Name = "command"
$talk = New-Object System.Speech.Recognition.DictationGrammar
$talk.Name = "talk"
$engine.LoadGrammar($commands)
$engine.LoadGrammar($talk)
$engine.SetInputToWaveFile($Wav)

# A pause splits speech into several results; together they are one line.
$kept = while ($true) {
    try { $result = $engine.Recognize() } catch { break }
    if ($null -eq $result) { break }
    [Console]::Error.WriteLine("'$($result.Text)' with confidence $([math]::Round($result.Confidence, 2))")
    $least = if ($result.Grammar.Name -eq "command") { $MinCommand } else { $MinTalk }
    if ($result.Confidence -ge $least) { $result.Text }
}
$engine.Dispose()
if ($kept) { [Console]::Out.WriteLine(($kept -join " ")) }
