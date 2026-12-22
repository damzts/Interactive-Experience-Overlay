# A natural voice in Spanish and English, on the processor: Supertonic 3 through sherpa-onnx.
# Run setup-voice.ps1 first. [voice] server in pulse.toml starts this and it stays loaded.
# [voice] command sends it a line as the body of a POST and gets a WAV file back, so another
# program that answers the same way can take its place.
param(
    # Which of its voices, from 0. -Samples lets you hear them all.
    [int]$Voice = 0,
    # For lines too short to tell. Each line is otherwise spoken in the language it is written in.
    [ValidateSet("es", "en")][string]$Language = "es",
    [ValidateRange(0.5, 2.0)][double]$Speed = 1.05,
    # Semitones higher or lower, 12 is an octave. She does not talk faster for it.
    [ValidateRange(-12, 12)][double]$Pitch = 0,
    # How much like a machine, from 0 to 1.
    [ValidateRange(0, 1)][double]$Robot = 0,
    # More sounds cleaner and takes longer. With 2, words start to get lost.
    [ValidateRange(1, 50)][int]$Steps = 3,
    [ValidateRange(1, 64)][int]$Threads = 4,
    [int]$Port = 7791,
    # Writes a clip of every voice in both languages to this folder, and ends.
    [string]$Samples
)
$ErrorActionPreference = "Stop"
$dir = Join-Path $PSScriptRoot "supertonic"
$lib = Join-Path $dir "sherpa-onnx-v1.13.8-win-x64-shared-MT-Release-lib\lib"
$model = Join-Path $dir "sherpa-onnx-supertonic-3-tts-int8-2026-05-11"
foreach ($path in $lib, $model) { if (-not (Test-Path $path)) { throw "$path is missing, run setup-voice.ps1" } }

Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;

namespace Pulse {
    public class Speaker {
        // SherpaOnnxOfflineTtsConfig of sherpa-onnx 1.13.8, 64-bit. Only what Supertonic needs.
        [StructLayout(LayoutKind.Explicit, Size = 448)]
        struct Config {
            [FieldOffset(56)] public int Threads;
            [FieldOffset(64)] public IntPtr Provider;
            [FieldOffset(360)] public IntPtr Duration;
            [FieldOffset(368)] public IntPtr Encoder;
            [FieldOffset(376)] public IntPtr Estimator;
            [FieldOffset(384)] public IntPtr Vocoder;
            [FieldOffset(392)] public IntPtr Json;
            [FieldOffset(400)] public IntPtr Indexer;
            [FieldOffset(408)] public IntPtr Style;
            [FieldOffset(424)] public int MaxSentences;
            [FieldOffset(440)] public float Silence;
        }
        [StructLayout(LayoutKind.Sequential)]
        struct Request {
            public float Silence, Speed; public int Voice; public IntPtr Reference; public int ReferenceLength, ReferenceRate;
            public IntPtr ReferenceText; public int Steps; public IntPtr Extra;
        }
        [StructLayout(LayoutKind.Sequential)]
        struct Audio { public IntPtr Samples; public int Count, Rate; }
        const string Dll = "sherpa-onnx-c-api.dll";
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern IntPtr LoadLibraryEx(string path, IntPtr file, int flags);
        [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)] static extern IntPtr SherpaOnnxCreateOfflineTts(ref Config config);
        [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)] static extern int SherpaOnnxOfflineTtsNumSpeakers(IntPtr tts);
        [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)] static extern IntPtr SherpaOnnxOfflineTtsGenerateWithConfig(IntPtr tts, IntPtr text, ref Request request, IntPtr callback, IntPtr arg);
        [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)] static extern void SherpaOnnxDestroyOfflineTtsGeneratedAudio(IntPtr audio);
        readonly IntPtr tts;
        public readonly int Voices;

        static IntPtr Utf8(string text) {
            byte[] bytes = Encoding.UTF8.GetBytes(text + "\0");
            IntPtr at = Marshal.AllocHGlobal(bytes.Length);
            Marshal.Copy(bytes, 0, at, bytes.Length);
            return at;
        }

        public Speaker(string lib, string model, int threads) {
            // By full path, because Windows has an older onnxruntime.dll of its own.
            foreach (string dll in new[] { "onnxruntime.dll", Dll })
                if (LoadLibraryEx(Path.Combine(lib, dll), IntPtr.Zero, 8) == IntPtr.Zero) throw new Exception("cannot load " + dll);
            Func<string, IntPtr> file = name => Utf8(Path.Combine(model, name));
            var config = new Config {
                Threads = threads, Provider = Utf8("cpu"), MaxSentences = 1, Silence = 0.2f,
                Duration = file("duration_predictor.int8.onnx"), Encoder = file("text_encoder.int8.onnx"),
                Estimator = file("vector_estimator.int8.onnx"), Vocoder = file("vocoder.int8.onnx"),
                Json = file("tts.json"), Indexer = file("unicode_indexer.bin"), Style = file("voice.bin")
            };
            tts = SherpaOnnxCreateOfflineTts(ref config);
            if (tts == IntPtr.Zero) throw new Exception("cannot load the voice from " + model);
            Voices = SherpaOnnxOfflineTtsNumSpeakers(tts);
        }

        static readonly string[] Spanish = "el la los las de del que y un una es por para con se lo te mi tu hola gracias pero como muy esto eso ya si al su yo eres soy vamos bien".Split(' ');
        static readonly string[] English = "the is are you i to of and it that this for with not what hello my your but how was we they do does be can good i'm it's don't let's".Split(' ');

        // Which language a line is written in. A few English words in a Spanish line are normal.
        public static string LanguageOf(string text, string otherwise) {
            if (Regex.IsMatch(text, "[\u00bf\u00a1\u00f1\u00e1\u00e9\u00ed\u00f3\u00fa]", RegexOptions.IgnoreCase)) return "es";
            string[] words = Regex.Split(text.ToLowerInvariant(), "[^\\p{L}']+");
            int es = words.Count(w => Spanish.Contains(w)), en = words.Count(w => English.Contains(w));
            return es > en ? "es" : en > es ? "en" : otherwise;
        }

        // A short echo rings like metal, and a hum multiplied into the voice makes it buzz.
        static void Machine(float[] sound, int rate, double amount) {
            if (amount <= 0) return;
            float before = sound.Max(s => Math.Abs(s)), after = 0;
            int echo = rate * 7 / 1000;
            for (int i = 0; i < sound.Length; i++) {
                double hum = 1 - amount * 0.5 * (1 - Math.Sin(2 * Math.PI * 70 * i / rate));
                sound[i] = (float)(sound[i] * hum + (i < echo ? 0 : sound[i - echo] * amount * 0.7));
                after = Math.Max(after, Math.Abs(sound[i]));
            }
            // As loud as it was.
            if (after > 0) for (int i = 0; i < sound.Length; i++) sound[i] *= before / after;
        }

        public byte[] Say(string text, string language, int voice, double speed, int steps, double pitch, double robot) {
            // Said slower and played faster by as much: higher, and just as long.
            double higher = Math.Pow(2, pitch / 12);
            IntPtr line = Utf8(text), extra = Utf8("{\"lang\": \"" + language + "\"}"), made = IntPtr.Zero;
            try {
                var request = new Request { Silence = 0.2f, Speed = (float)(speed / higher), Voice = voice, Steps = steps, Extra = extra };
                made = SherpaOnnxOfflineTtsGenerateWithConfig(tts, line, ref request, IntPtr.Zero, IntPtr.Zero);
                if (made == IntPtr.Zero) throw new Exception("the voice made no sound");
                var audio = (Audio)Marshal.PtrToStructure(made, typeof(Audio));
                var samples = new float[audio.Count];
                Marshal.Copy(audio.Samples, samples, 0, audio.Count);
                audio.Rate = (int)(audio.Rate * higher);
                Machine(samples, audio.Rate, robot);
                var wav = new MemoryStream();
                var w = new BinaryWriter(wav);
                w.Write("RIFF".ToCharArray()); w.Write(36 + samples.Length * 2); w.Write("WAVEfmt ".ToCharArray());
                w.Write(16); w.Write((short)1); w.Write((short)1); w.Write(audio.Rate); w.Write(audio.Rate * 2);
                w.Write((short)2); w.Write((short)16); w.Write("data".ToCharArray()); w.Write(samples.Length * 2);
                foreach (float s in samples) w.Write((short)(Math.Max(-1f, Math.Min(1f, s)) * 32767));
                return wav.ToArray();
            } finally {
                if (made != IntPtr.Zero) SherpaOnnxDestroyOfflineTtsGeneratedAudio(made);
                Marshal.FreeHGlobal(line); Marshal.FreeHGlobal(extra);
            }
        }
    }
}
'@

$speaker = New-Object Pulse.Speaker($lib, $model, $Threads)
if ($Voice -lt 0 -or $Voice -ge $speaker.Voices) { throw "there is no voice $Voice, use 0 to $($speaker.Voices - 1)" }
if ($Samples) {
    $folder = (New-Item -ItemType Directory -Force $Samples).FullName
    $lines = @{ es = "$([char]0xa1)Hola, soy Ene! $([char]0xbf)Listos para el stream de hoy? Creo que este jefe nos va a ganar otra vez."; en = "Hi, I'm Ene! Ready for today's stream? I think this boss is going to beat us again." }
    foreach ($number in 0..($speaker.Voices - 1)) {
        foreach ($language in "es", "en") {
            [IO.File]::WriteAllBytes("$folder\voice-$number-$language.wav", $speaker.Say($lines[$language], $language, $number, $Speed, $Steps, $Pitch, $Robot))
        }
    }
    Write-Host "$($speaker.Voices) voices are in $folder"
    return
}

# The hub holds our input open. When it closes, the hub is gone and so are we.
$closed = [Console]::OpenStandardInput().ReadAsync((New-Object byte[] 1), 0, 1)
$listener = New-Object System.Net.HttpListener
$listener.Prefixes.Add("http://localhost:$Port/")
$listener.Start()
[Console]::Error.WriteLine("the neural voice is ready")
while (-not $closed.IsCompleted) {
    $next = $listener.GetContextAsync()
    while (-not $next.Wait(200)) { if ($closed.IsCompleted) { return } }
    $request, $response = $next.Result.Request, $next.Result.Response
    try {
        # A web page always says where it is from. None has business here.
        if ($request.Headers["Origin"] -or $request.HttpMethod -ne "POST" -or $request.ContentLength64 -gt 4096) { $response.StatusCode = 403; continue }
        $text = (New-Object IO.StreamReader($request.InputStream, [Text.Encoding]::UTF8)).ReadToEnd().Trim()
        $wav = $speaker.Say($text, [Pulse.Speaker]::LanguageOf($text, $Language), $Voice, $Speed, $Steps, $Pitch, $Robot)
        $response.ContentType = "audio/wav"
        $response.OutputStream.Write($wav, 0, $wav.Length)
    } catch {
        [Console]::Error.WriteLine("a line was not voiced: $_")
        try { $response.StatusCode = 500 } catch { }
    } finally {
        try { $response.Close() } catch { }
    }
}
