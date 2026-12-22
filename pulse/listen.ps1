# The default mic: Windows' built-in speech recognition, listening only while a key is held.
# Prints what was said, one line per press. The hub decides whether it is a command or talk.
# Short commands are matched much better than free speech.
# Any program with the same contract can replace it under [mic] command in pulse.toml.
param(
    [string]$Key = "F9",
    # Below these, what was heard is thrown away.
    [ValidateRange(0.0, 1.0)][double]$MinCommand = 0.6,
    [ValidateRange(0.0, 1.0)][double]$MinTalk = 0.4,
    # Recognize a WAV file instead of the microphone, to try the grammar.
    [string]$Wav
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Speech, System.Windows.Forms
Add-Type -Namespace Pulse -Name Keyboard -MemberDefinition '[DllImport("user32.dll")] public static extern short GetAsyncKeyState(int key);'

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

# A pause splits speech into several results; together they are one line.
function Write-Heard($results) {
    $kept = foreach ($result in $results) {
        if ($null -eq $result) { continue }
        [Console]::Error.WriteLine("heard '$($result.Text)' with confidence $([math]::Round($result.Confidence, 2))")
        $least = if ($result.Grammar.Name -eq "command") { $MinCommand } else { $MinTalk }
        if ($result.Confidence -ge $least) { $result.Text }
    }
    if ($kept) {
        [Console]::Out.WriteLine(($kept -join " "))
        [Console]::Out.Flush()
    }
}

if ($Wav) {
    $engine.SetInputToWaveFile($Wav)
    Write-Heard @(while ($true) {
            try { $result = $engine.Recognize() } catch { break }
            if ($null -eq $result) { break }
            $result
        })
    return
}

$code = [int][System.Windows.Forms.Keys]$Key
function Test-Held { ([Pulse.Keyboard]::GetAsyncKeyState($code) -band 0x8000) -ne 0 }
$engine.SetInputToDefaultAudioDevice()
Register-ObjectEvent $engine SpeechRecognized -SourceIdentifier heard | Out-Null
# The hub holds our input open. When it closes, the hub is gone and so are we.
$closed = [Console]::OpenStandardInput().ReadAsync((New-Object byte[] 1), 0, 1)
[Console]::Error.WriteLine("hold $Key and speak")
while (-not $closed.IsCompleted) {
    if (Test-Held) {
        $engine.RecognizeAsync([System.Speech.Recognition.RecognizeMode]::Multiple)
        while ((Test-Held) -and -not $closed.IsCompleted) { Start-Sleep -Milliseconds 30 }
        # Lets the phrase being said finish.
        $engine.RecognizeAsyncStop()
        Start-Sleep -Milliseconds 700
        $events = @(Get-Event -SourceIdentifier heard -ErrorAction SilentlyContinue)
        Write-Heard @($events | ForEach-Object { $_.SourceEventArgs.Result })
        $events | ForEach-Object { Remove-Event -EventIdentifier $_.EventIdentifier }
    }
    Start-Sleep -Milliseconds 30
}
