# Listens to the default microphone. With -Server it prints what was said, which is what [mic] listen
# wants. The sound goes from memory to that recognizer and is never on the disk. Without -Server it
# prints the path of a WAV file in place of the words, for [mic] record and transcribe.
# While the mic is open it cuts at pauses. While the hold key is down it records everything.
# Each line starts with what it is:
#   part  what there is so far, for live captions
#   said  a finished sentence. A path stands alone, without this word
#   held  the same, with the key held, which means that it was said to her
#   more  a long sentence was cut at a breath and goes on in the next line
#   end   nothing followed the last "more"
#   drop  forget that sentence, because the mic was closed halfway
#   missed  and one of the first four: the recognizer gave no answer for that. Only with -Server
# Keys are named as in F9, M, 5, Ctrl+Shift+M, Mouse4 or Mouse5. "" is no key.
param(
    # Where a recognizer takes a WAV file as the servers of whisper.cpp and NeMo do, like http://127.0.0.1:7790/inference
    [string]$Server,
    # Told to it with each recording, if it wants that. Whisper's server knows it from its start.
    [string]$Language,
    # Taught to NeMo with each recording, with a comma between them. More than 2 makes it write them for other words.
    [string]$Names,
    [ValidateRange(0, 5)][double]$NameBoost = 2,
    # How long it may take for one recording.
    [ValidateRange(1, 120)][int]$ServerSeconds = 10,
    # Hold to talk to her, without her name.
    [string]$HoldKey = "F9",
    # Press to open or close the mic. Other programs do not get this key.
    [string]$OpenKey = "F10",
    # Start with the mic closed.
    [switch]$Closed,
    # Quieter than this is never speech (0 to 32767). Raise it if noise is taken for words.
    [ValidateRange(1, 32767)][int]$MinLevel = 250,
    # Speech is this many times louder than the room.
    [ValidateRange(1.1, 20)][double]$OverRoom = 3,
    # Cuts up a 16 kHz mono 16-bit WAV file instead of the microphone, at the speed it was spoken, to try the settings.
    [string]$File,
    # With -File, as if the hold key was down all the time.
    [switch]$Held
)
$ErrorActionPreference = "Stop"
Add-Type -ReferencedAssemblies System.Windows.Forms -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.IO;
using System.Net;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;

namespace Pulse {
    // What a clip is of. The names are what is printed.
    public enum Take { part, said, held, more, end, drop }

    // Where the clips go.
    public interface IClips {
        // `sound` is null for `end` and `drop`. `same` says that nothing was said since the last `part`.
        void Tell(Take take, byte[] sound, bool same);
        // Waits until all of them are dealt with.
        void Finish();
    }

    // Cuts a stream of sound into one clip for each thing said.
    public class Cutter {
        public const int Rate = 16000, FrameMs = 30, FrameBytes = Rate * 2 * FrameMs / 1000;
        const int LeadMs = 300, StartMs = 90, LeastVoiceMs = 240;
        // A pause ends a clip. After LongMs a short one is enough, so captions keep up.
        const int PauseMs = 700, LongMs = 4000, ShortPauseMs = 210, MostMs = 8000, RoomMs = 3000;
        const int LeastHeldMs = 300;
        // A pause this long may be the end, so the words are looked up while we wait for the rest of it.
        const int EarlyMs = 240;
        // New speech worth another look at an unfinished clip.
        public const int PartMs = 300;
        readonly double minLevel, overRoom;
        readonly IClips clips;
        readonly bool early;
        readonly Queue<byte[]> lead = new Queue<byte[]>();
        readonly Queue<double> room = new Queue<double>();
        readonly List<byte[]> kept = new List<byte[]>();
        // Whether the last clip was cut before the end of the sentence.
        bool talking, unfinished;
        // Whether the last `part` has all that was said.
        bool same;
        int loudMs, voiceMs, quietMs, newMs;
        public bool Holding { get; private set; }

        public Cutter(double minLevel, double overRoom, bool early, IClips clips) {
            this.minLevel = minLevel; this.overRoom = overRoom; this.early = early; this.clips = clips;
        }

        static double Level(byte[] frame) {
            double sum = 0;
            for (int i = 0; i < frame.Length; i += 2) { double s = BitConverter.ToInt16(frame, i); sum += s * s; }
            return Math.Sqrt(sum / (frame.Length / 2));
        }

        // The quietest moment of the last seconds is the room. Speech always has gaps.
        double Room(double level) {
            room.Enqueue(level);
            if (room.Count > RoomMs / FrameMs) room.Dequeue();
            double least = double.MaxValue;
            foreach (double l in room) least = Math.Min(least, l);
            return least;
        }

        public void Hear(byte[] frame) {
            double level = Level(frame);
            bool loud = level >= Math.Max(minLevel, Room(level) * overRoom);
            if (Holding) { HearHeld(frame, loud); return; }
            if (!talking) {
                lead.Enqueue(frame);
                if (lead.Count > (LeadMs + StartMs) / FrameMs) lead.Dequeue();
                loudMs = loud ? loudMs + FrameMs : 0;
                if (!loud) quietMs += FrameMs;
                if (unfinished && quietMs >= PauseMs) Finish();
                if (loudMs < StartMs) return;
                talking = true;
                kept.AddRange(lead);
                lead.Clear();
                voiceMs = loudMs;
                // The first look waits for twice as much. A single syllable is heard as anything.
                newMs = loudMs - PartMs;
                quietMs = 0;
                return;
            }
            kept.Add(frame);
            if (loud) { voiceMs += FrameMs; newMs += FrameMs; quietMs = 0; same = false; } else quietMs += FrameMs;
            int length = kept.Count * FrameMs;
            if (quietMs >= PauseMs) End();
            else if ((length >= LongMs && quietMs >= ShortPauseMs) || length >= MostMs) Cut();
            else if (early && quietMs == EarlyMs && Spoken()) Look(true);
            else if (newMs >= PartMs) Look(false);
        }

        void Look(bool all) {
            newMs = 0;
            same = all;
            clips.Tell(Take.part, Join(kept), false);
        }

        void HearHeld(byte[] frame, bool loud) {
            kept.Add(frame);
            newMs += FrameMs;
            quietMs = loud ? 0 : quietMs + FrameMs;
            int length = kept.Count * FrameMs;
            if ((length >= LongMs && quietMs >= ShortPauseMs) || length >= MostMs) {
                clips.Tell(Take.more, Join(kept), false);
                unfinished = true;
                Forget();
            } else if (newMs >= PartMs) Look(false);
        }

        // The hold key went down.
        public void Hold() {
            End();
            Holding = true;
            newMs = quietMs = 0;
        }

        // The hold key was let go. A tap is not speech. After a cut there is always a last clip,
        // because only that one says that the key was held.
        public void Release() {
            Holding = false;
            int least = LeastHeldMs / FrameMs;
            if (unfinished) while (kept.Count < least) kept.Add(new byte[FrameBytes]);
            if (kept.Count >= least) clips.Tell(Take.held, Join(kept), false);
            unfinished = false;
            quietMs = 0;
            Forget();
        }

        void Forget() {
            kept.Clear();
            lead.Clear();
            talking = same = false;
            loudMs = 0;
        }

        // A click or a cough is not speech.
        bool Spoken() { return talking && voiceMs >= LeastVoiceMs; }

        // The pause so far still counts toward the one that ends the sentence.
        void Cut() {
            if (Spoken()) { clips.Tell(Take.more, Join(kept), false); unfinished = true; }
            Forget();
        }

        void Finish() {
            if (unfinished) clips.Tell(Take.end, null, false);
            unfinished = false;
        }

        // The sentence is over.
        public void End() {
            if (Spoken()) { clips.Tell(Take.said, Join(kept), same); unfinished = false; }
            Finish();
            Forget();
        }

        // The mic was closed. What was being said is not kept, and half a sentence is no command.
        public void Close() {
            // The hold key works with a closed mic, so it goes on.
            if (Holding) return;
            if (unfinished && talking) { clips.Tell(Take.drop, null, false); unfinished = false; }
            Finish();
            Forget();
        }

        public static byte[] Join(List<byte[]> frames) {
            byte[] all = new byte[frames.Count * FrameBytes];
            for (int i = 0; i < frames.Count; i++) Buffer.BlockCopy(frames[i], 0, all, i * FrameBytes, FrameBytes);
            return all;
        }
    }

    public static class Wav {
        public static byte[] Of(byte[] sound) {
            var wav = new MemoryStream();
            var w = new BinaryWriter(wav);
            w.Write("RIFF".ToCharArray()); w.Write(36 + sound.Length); w.Write("WAVEfmt ".ToCharArray());
            w.Write(16); w.Write((short)1); w.Write((short)1); w.Write(Cutter.Rate); w.Write(Cutter.Rate * 2);
            w.Write((short)2); w.Write((short)16); w.Write("data".ToCharArray()); w.Write(sound.Length); w.Write(sound);
            return wav.ToArray();
        }
    }

    // Saves each clip and prints its path.
    public class Files : IClips {
        static readonly int me = System.Diagnostics.Process.GetCurrentProcess().Id;
        readonly string dir;
        int saved;
        public Files(string dir) { this.dir = Directory.CreateDirectory(dir).FullName; }

        public void Tell(Take take, byte[] sound, bool same) {
            string path = "";
            if (sound != null) {
                // Numbered, because two clips can end within one tick of the clock.
                path = Path.Combine(dir, DateTime.Now.Ticks + "-" + me + "-" + saved++ + ".wav");
                File.WriteAllBytes(path, Wav.Of(sound));
            }
            string mark = take == Take.said ? "" : sound == null ? take.ToString() : take + " ";
            Console.Out.WriteLine(mark + path);
            Console.Out.Flush();
        }

        public void Finish() { }
    }

    // Sends each clip to a recognizer, one at a time, and prints the words.
    public class Words : IClips {
        class Clip { public Take Take; public byte[] Sound; public bool Same; }
        const string Edge = "pulse-7f3a9c51";
        readonly Uri server;
        readonly string language, taught;
        readonly int limit;
        readonly Queue<Clip> waiting = new Queue<Clip>();
        readonly Thread worker;
        readonly StreamWriter output = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)) { AutoFlush = true };
        bool finished, failing;

        public Words(string server, string language, string taught, int seconds) {
            this.taught = taught;
            this.language = language;
            this.server = new Uri(server);
            limit = seconds * 1000;
            worker = new Thread(Work) { IsBackground = true };
            worker.Start();
        }

        public void Tell(Take take, byte[] sound, bool same) {
            lock (waiting) {
                waiting.Enqueue(new Clip { Take = take, Sound = sound, Same = same });
                Monitor.Pulse(waiting);
            }
        }

        public void Finish() {
            lock (waiting) { finished = true; Monitor.Pulse(waiting); }
            worker.Join();
        }

        void Work() {
            // The words of the last `part`, or null if it was passed over or got no answer.
            string looked = null;
            while (true) {
                Clip clip;
                bool newer;
                lock (waiting) {
                    while (waiting.Count == 0) { if (finished) return; Monitor.Wait(waiting); }
                    clip = waiting.Dequeue();
                    newer = waiting.Count > 0;
                }
                if (clip.Sound == null) { output.WriteLine(clip.Take); continue; }
                // Speech has moved on, so only the newest look at it is worth the time.
                if (clip.Take == Take.part && newer) { looked = null; continue; }
                string words = clip.Same && looked != null ? looked : Ask(clip.Sound);
                looked = clip.Take == Take.part ? words : null;
                output.WriteLine(words == null ? "missed " + clip.Take : clip.Take + " " + words);
            }
        }

        static void Field(Stream to, string head, byte[] body) {
            byte[] start = Encoding.ASCII.GetBytes("--" + Edge + "\r\nContent-Disposition: form-data; " + head + "\r\n\r\n");
            to.Write(start, 0, start.Length);
            to.Write(body, 0, body.Length);
            to.Write(new byte[] { 13, 10 }, 0, 2);
        }

        string Ask(byte[] sound) {
            try {
                var form = new MemoryStream();
                Field(form, "name=\"response_format\"", Encoding.ASCII.GetBytes("text"));
                if (language != "") Field(form, "name=\"language\"", Encoding.ASCII.GetBytes(language));
                if (taught != "") Field(form, "name=\"speech_contexts\"", Encoding.UTF8.GetBytes(taught));
                Field(form, "name=\"file\"; filename=\"mic.wav\"\r\nContent-Type: audio/wav", Wav.Of(sound));
                byte[] end = Encoding.ASCII.GetBytes("--" + Edge + "--\r\n");
                form.Write(end, 0, end.Length);
                var request = (HttpWebRequest)WebRequest.Create(server);
                request.Method = "POST";
                request.ContentType = "multipart/form-data; boundary=" + Edge;
                request.ContentLength = form.Length;
                request.Timeout = request.ReadWriteTimeout = limit;
                // Looking for a proxy, and asking first whether it may send, only cost time here.
                request.Proxy = null;
                request.ServicePoint.Expect100Continue = false;
                request.ServicePoint.UseNagleAlgorithm = false;
                using (var body = request.GetRequestStream()) form.WriteTo(body);
                using (var response = request.GetResponse())
                using (var text = new StreamReader(response.GetResponseStream(), Encoding.UTF8)) {
                    string words = string.Join(" ", text.ReadToEnd().Split((char[])null, StringSplitOptions.RemoveEmptyEntries));
                    failing = false;
                    return words;
                }
            } catch (Exception why) {
                // Once, and not for each clip of a server that is still loading.
                if (!failing) Console.Error.WriteLine("the recognizer did not answer: " + why.Message);
                failing = true;
                return null;
            }
        }
    }

    // A key with the modifiers that go with it.
    public class Shortcut {
        [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
        [DllImport("user32.dll")] static extern bool RegisterHotKey(IntPtr window, int id, int modifiers, int key);
        [DllImport("user32.dll")] static extern bool PeekMessage(out Msg message, IntPtr window, int first, int last, int remove);
        [StructLayout(LayoutKind.Sequential)]
        struct Msg { public IntPtr Window; public int Id; public IntPtr W, L; public int Time, X, Y, Private; }
        const int HotKey = 0x312, NoRepeat = 0x4000;
        readonly string name;
        readonly int key, modifiers;
        readonly List<int> with = new List<int>();
        bool registered, wasDown;

        public Shortcut(string name) {
            this.name = name;
            string[] parts = name.Split('+');
            for (int i = 0; i < parts.Length; i++) {
                string part = parts[i].Trim().ToLowerInvariant();
                if (i < parts.Length - 1) {
                    if (part == "alt") { modifiers |= 1; with.Add((int)Keys.Menu); }
                    else if (part == "ctrl") { modifiers |= 2; with.Add((int)Keys.ControlKey); }
                    else if (part == "shift") { modifiers |= 4; with.Add((int)Keys.ShiftKey); }
                    else throw Unknown();
                    continue;
                }
                if (part == "mouse4") part = "xbutton1";
                if (part == "mouse5") part = "xbutton2";
                // A bare number would be read as a key code.
                if (part.Length == 1 && char.IsDigit(part[0])) part = "d" + part;
                Keys found;
                if (part == "" || char.IsDigit(part[0]) || !Enum.TryParse(part, true, out found) || (int)found < 1 || (int)found > 254) throw Unknown();
                key = (int)found;
            }
        }

        Exception Unknown() { return new Exception("unknown key '" + name + "', use one like F9, M, Ctrl+Shift+M or Mouse4"); }

        public bool Same(Shortcut other) { return key == other.key && modifiers == other.modifiers; }

        public bool Down() {
            foreach (int k in with) if ((GetAsyncKeyState(k) & 0x8000) == 0) return false;
            return (GetAsyncKeyState(key) & 0x8000) != 0;
        }

        // Windows reports a registered key whichever window has the focus. It has none for
        // mouse buttons, and refuses a key another program registered.
        public void Register() {
            registered = key > 6 && RegisterHotKey(IntPtr.Zero, 1, modifiers | NoRepeat, key);
            if (!registered && key > 6) Console.Error.WriteLine(name + " is also used by another program, which may react to it too");
        }

        public bool Pressed() {
            Msg message;
            if (registered) return PeekMessage(out message, IntPtr.Zero, HotKey, HotKey, 1);
            bool down = Down(), pressed = down && !wasDown;
            wasDown = down;
            return pressed;
        }
    }

    public static class Ears {
        [StructLayout(LayoutKind.Sequential, Pack = 2)]
        struct Format { public short Tag, Channels; public int Rate, BytesPerSec; public short Align, Bits, Extra; }
        [StructLayout(LayoutKind.Sequential)]
        struct Header { public IntPtr Data; public int Length, Recorded; public IntPtr User; public int Flags, Loops; public IntPtr Next, Reserved; }
        [DllImport("winmm.dll")] static extern int waveInOpen(out IntPtr wave, int device, ref Format format, IntPtr callback, IntPtr instance, int flags);
        [DllImport("winmm.dll")] static extern int waveInPrepareHeader(IntPtr wave, IntPtr header, int size);
        [DllImport("winmm.dll")] static extern int waveInAddBuffer(IntPtr wave, IntPtr header, int size);
        [DllImport("winmm.dll")] static extern int waveInStart(IntPtr wave);
        [DllImport("winmm.dll")] static extern int waveInReset(IntPtr wave);
        [DllImport("winmm.dll")] static extern int waveInClose(IntPtr wave);
        const int Done = 1, Buffers = 16;

        static void Check(int code, string what) {
            if (code != 0) throw new Exception("the microphone refused to " + what + " (error " + code + ")");
        }

        public static void FromFile(string file, bool held, Cutter cutter) {
            if (held) cutter.Hold();
            byte[] all = File.ReadAllBytes(file);
            var clock = System.Diagnostics.Stopwatch.StartNew();
            for (int at = 44; at + Cutter.FrameBytes <= all.Length; at += Cutter.FrameBytes) {
                byte[] frame = new byte[Cutter.FrameBytes];
                Buffer.BlockCopy(all, at, frame, 0, frame.Length);
                cutter.Hear(frame);
                int ahead = (at - 44) / Cutter.FrameBytes * Cutter.FrameMs - (int)clock.ElapsedMilliseconds;
                if (ahead > 0) Thread.Sleep(ahead);
            }
            if (held) cutter.Release();
            cutter.End();
        }

        // The hub holds our input open. When it closes, the hub is gone and so are we.
        public static void FromMic(Cutter cutter, string holdKey, string openKey, bool open) {
            Shortcut hold = holdKey == "" ? null : new Shortcut(holdKey), toggle = openKey == "" ? null : new Shortcut(openKey);
            if (hold != null && toggle != null && hold.Same(toggle)) throw new Exception("the hold key and the open key are both " + holdKey);
            if (toggle != null) toggle.Register();
            if (hold != null) Console.Error.WriteLine("hold " + holdKey + " to talk to her");
            Console.Error.WriteLine("the mic is " + (open ? "open" : "closed") + (toggle == null ? "" : ", " + openKey + " changes that"));
            var closed = Console.OpenStandardInput().ReadAsync(new byte[1], 0, 1);
            var format = new Format { Tag = 1, Channels = 1, Rate = Cutter.Rate, BytesPerSec = Cutter.Rate * 2, Align = 2, Bits = 16 };
            int size = Marshal.SizeOf(typeof(Header));
            int flags = Marshal.OffsetOf(typeof(Header), "Flags").ToInt32(), recorded = Marshal.OffsetOf(typeof(Header), "Recorded").ToInt32();
            IntPtr wave;
            Check(waveInOpen(out wave, -1, ref format, IntPtr.Zero, IntPtr.Zero, 0), "open");
            try {
                var headers = new IntPtr[Buffers];
                for (int i = 0; i < Buffers; i++) {
                    headers[i] = Marshal.AllocHGlobal(size);
                    Marshal.StructureToPtr(new Header { Data = Marshal.AllocHGlobal(Cutter.FrameBytes), Length = Cutter.FrameBytes }, headers[i], false);
                    Check(waveInPrepareHeader(wave, headers[i], size), "prepare");
                    Check(waveInAddBuffer(wave, headers[i], size), "record");
                }
                Check(waveInStart(wave), "start");
                var silent = System.Diagnostics.Stopwatch.StartNew();
                for (int next = 0; !closed.IsCompleted; ) {
                    if (toggle != null && toggle.Pressed()) {
                        open = !open;
                        // What was being said when the mic was closed is not kept.
                        if (!open) cutter.Close();
                        Console.Error.WriteLine("the mic is " + (open ? "open" : "closed"));
                        Console.Beep(open ? 880 : 440, 80);
                    }
                    bool down = hold != null && hold.Down();
                    if (down && !cutter.Holding) cutter.Hold();
                    if (!down && cutter.Holding) cutter.Release();
                    if ((Marshal.ReadInt32(headers[next], flags) & Done) == 0) {
                        // An unplugged microphone just stops filling buffers.
                        if (silent.ElapsedMilliseconds > 5000) throw new Exception("the microphone stopped sending sound");
                        Thread.Sleep(10);
                        continue;
                    }
                    silent.Restart();
                    if (Marshal.ReadInt32(headers[next], recorded) == Cutter.FrameBytes) {
                        byte[] frame = new byte[Cutter.FrameBytes];
                        Marshal.Copy(Marshal.ReadIntPtr(headers[next]), frame, 0, frame.Length);
                        if (cutter.Holding || open) cutter.Hear(frame);
                    }
                    Check(waveInAddBuffer(wave, headers[next], size), "record");
                    next = (next + 1) % Buffers;
                }
            } finally {
                waveInReset(wave);
                waveInClose(wave);
            }
        }
    }
}
'@

$taught = if ($Names) { ConvertTo-Json -Compress -Depth 3 -InputObject @(@{ phrases = @($Names -split ","); boost = $NameBoost }) } else { "" }
$clips = if ($Server) { New-Object Pulse.Words($Server, $Language, $taught, $ServerSeconds) } else { New-Object Pulse.Files((Join-Path $PSScriptRoot "cache\mic")) }
# Without -Server each look starts a program, so there is no early one.
$cutter = New-Object Pulse.Cutter($MinLevel, $OverRoom, [bool]$Server, $clips)
if ($File) {
    [Pulse.Ears]::FromFile((Resolve-Path $File).Path, $Held, $cutter)
    $clips.Finish()
} else {
    [Pulse.Ears]::FromMic($cutter, $HoldKey, $OpenKey, -not $Closed)
}
