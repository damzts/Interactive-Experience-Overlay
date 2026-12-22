# The default mic: Windows' built-in speech recognition, listening only while a key is held.
# Prints one command word per line. It knows these phrases and no others.
# Any program with the same contract can replace it under [mic] command in pulse.toml.
param(
    [string]$Key = "F9",
    [ValidateRange(0.0, 1.0)][double]$MinConfidence = 0.8,
    # Recognize a WAV file instead of the microphone, to try the grammar.
    [string]$Wav
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Speech, System.Windows.Forms
Add-Type -Namespace Pulse -Name Keyboard -MemberDefinition '[DllImport("user32.dll")] public static extern short GetAsyncKeyState(int key);'

$phrases = @{ "shush" = "shush"; "be quiet" = "shush"; "clear chat" = "clear"; "clear the screen" = "clear" }
$engine = New-Object System.Speech.Recognition.SpeechRecognitionEngine([System.Globalization.CultureInfo]"en-US")
$choices = New-Object System.Speech.Recognition.Choices([string[]]$phrases.Keys)
$builder = New-Object System.Speech.Recognition.GrammarBuilder($choices)
$builder.Culture = $engine.RecognizerInfo.Culture
$engine.LoadGrammar((New-Object System.Speech.Recognition.Grammar($builder)))

function Write-Command($result) {
    if ($null -eq $result) { return }
    [Console]::Error.WriteLine("heard '$($result.Text)' with confidence $([math]::Round($result.Confidence, 2))")
    if ($result.Confidence -lt $MinConfidence) { return }
    [Console]::Out.WriteLine($phrases[$result.Text])
    [Console]::Out.Flush()
}

if ($Wav) {
    $engine.SetInputToWaveFile($Wav)
    Write-Command ($engine.Recognize())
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
        foreach ($event in @(Get-Event -SourceIdentifier heard -ErrorAction SilentlyContinue)) {
            Write-Command $event.SourceEventArgs.Result
            Remove-Event -EventIdentifier $event.EventIdentifier
        }
    }
    Start-Sleep -Milliseconds 30
}
