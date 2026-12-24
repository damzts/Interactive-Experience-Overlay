// What the voices that come with Pulse do with a line and with its sound, whichever engine makes it.
namespace Pulse {
    using System;
    using System.Linq;
    using System.Text;
    using System.Text.RegularExpressions;

    public static class Sound {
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
        public static void Machine(float[] sound, int rate, double amount) {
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

        // The same for a WAV file with 16-bit mono sound, which is changed in place.
        public static void Machine(byte[] wav, double amount) {
            if (amount <= 0) return;
            int rate = BitConverter.ToInt32(wav, 24), at = 12;
            while (Encoding.ASCII.GetString(wav, at, 4) != "data") at += 8 + BitConverter.ToInt32(wav, at + 4);
            at += 8;
            var sound = new float[(wav.Length - at) / 2];
            for (int i = 0; i < sound.Length; i++) sound[i] = BitConverter.ToInt16(wav, at + 2 * i) / 32768f;
            Machine(sound, rate, amount);
            for (int i = 0; i < sound.Length; i++)
                BitConverter.GetBytes((short)(Math.Max(-1f, Math.Min(1f, sound[i])) * 32767)).CopyTo(wav, at + 2 * i);
        }
    }
}
