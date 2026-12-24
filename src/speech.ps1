$ErrorActionPreference='Stop'
[Console]::InputEncoding=New-Object Text.UTF8Encoding($false)
[Console]::OutputEncoding=New-Object Text.UTF8Encoding($false)
Add-Type -AssemblyName System.Speech
Add-Type -ReferencedAssemblies System.Speech -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Speech.Recognition;
using System.Speech.Synthesis;
using System.Threading;

public static class Phasmo {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)]
  struct Caps { public ushort a, b; public uint c; [MarshalAs(UnmanagedType.ByValTStr, SizeConst=32)] public string name; public uint d; public ushort e, f; }
  [DllImport("winmm.dll")] static extern uint waveInGetNumDevs();
  [DllImport("winmm.dll")] static extern uint waveInMessage(IntPtr h, uint m, out uint id, out uint flags);
  [DllImport("winmm.dll", EntryPoint="waveInGetDevCapsW")] static extern uint waveInGetDevCaps(IntPtr id, out Caps c, uint size);

  static readonly object gate = new object();
  static readonly object second = new object();
  static readonly ManualResetEvent done = new ManualResetEvent(true);
  static List<string> phrases = new List<string>();
  static SpeechRecognitionEngine ear, free;
  static SpeechSynthesizer voice;
  static volatile bool quiet;
  static volatile bool on;
  static byte[] clip;
  static int level = -1;

  static void Say(params string[] parts) {
    for (int i = 0; i < parts.Length; i++) parts[i] = (parts[i] ?? "").Replace('\t', ' ').Replace('\r', ' ').Replace('\n', ' ');
    lock (gate) { Console.Out.WriteLine(string.Join("\t", parts)); Console.Out.Flush(); }
  }
  static string Num(float f) { return f.ToString(CultureInfo.InvariantCulture); }

  static RecognizerInfo Pick() {
    RecognizerInfo best = null;
    foreach (RecognizerInfo r in SpeechRecognitionEngine.InstalledRecognizers()) {
      if (!r.Culture.Name.StartsWith("en")) continue;
      if (best == null || r.Culture.Name == "en-US") best = r;
    }
    return best;
  }

  // The name of the microphone Windows hands out by default.
  static string Mic() {
    try {
      if (waveInGetNumDevs() == 0) return "";
      uint id, flags; Caps c;
      if (waveInMessage(new IntPtr(-1), 0x2015, out id, out flags) != 0) id = 0;
      if (waveInGetDevCaps(new IntPtr((int)id), out c, (uint)Marshal.SizeOf(typeof(Caps))) == 0) return c.name;
    } catch (Exception) { }
    return "";
  }

  static void Keep(RecognitionResult r) {
    if (r == null || r.Audio == null) return;
    byte[] b;
    using (MemoryStream m = new MemoryStream()) { r.Audio.WriteToWaveStream(m); b = m.ToArray(); }
    clip = b;
    Say("CLIP");
    // The same recording again, this time for any English and not just the game's phrases.
    ThreadPool.QueueUserWorkItem(delegate {
      lock (second) {
        string text = "";
        try {
          if (free == null) { free = new SpeechRecognitionEngine(Pick()); free.LoadGrammar(new DictationGrammar()); }
          free.SetInputToWaveStream(new MemoryStream(b));
          RecognitionResult x = free.Recognize();
          if (x != null) text = x.Text;
        } catch (Exception) { }
        Say("FREE", text);
      }
    });
  }

  static bool Ear() {
    if (ear != null) return true;
    RecognizerInfo r = Pick();
    if (r == null) { Say("NORECOGNISER"); return false; }
    SpeechRecognitionEngine e = new SpeechRecognitionEngine(r);
    GrammarBuilder b = new GrammarBuilder(); b.Culture = r.Culture; b.Append(new Choices(phrases.ToArray()));
    e.LoadGrammar(new Grammar(b));
    // Learners pause between words.
    e.EndSilenceTimeout = TimeSpan.FromSeconds(0.6);
    e.EndSilenceTimeoutAmbiguous = TimeSpan.FromSeconds(0.9);
    e.AudioLevelUpdated += delegate(object s, AudioLevelUpdatedEventArgs a) {
      if (a.AudioLevel == level) return;
      level = a.AudioLevel; Say("LEVEL", level.ToString());
    };
    e.AudioSignalProblemOccurred += delegate(object s, AudioSignalProblemOccurredEventArgs a) { if (!quiet) Say("PROBLEM", a.AudioSignalProblem.ToString()); };
    e.SpeechDetected += delegate { if (!quiet) Say("VOICE"); };
    e.SpeechHypothesized += delegate(object s, SpeechHypothesizedEventArgs a) { if (!quiet) Say("GUESS", a.Result.Text); };
    e.SpeechRecognized += delegate(object s, SpeechRecognizedEventArgs a) {
      if (quiet) return;
      List<string> l = new List<string>(); l.Add("HEARD"); l.Add(Num(a.Result.Confidence)); l.Add(a.Result.Text);
      foreach (RecognizedWordUnit w in a.Result.Words) { l.Add(w.Text); l.Add(Num(w.Confidence)); }
      Say(l.ToArray()); Keep(a.Result);
    };
    e.SpeechRecognitionRejected += delegate(object s, SpeechRecognitionRejectedEventArgs a) { if (quiet) return; Say("UNSURE"); Keep(a.Result); };
    e.RecognizeCompleted += delegate(object s, RecognizeCompletedEventArgs a) {
      done.Set();
      if (a.Error != null) Say("ERROR", a.Error.Message);
      if (on) { on = false; Say("OFF"); }
    };
    ear = e;
    return true;
  }

  static void Open(string file) {
    if (on || !Ear()) return;
    try {
      if (file == null) ear.SetInputToDefaultAudioDevice(); else ear.SetInputToWaveFile(file);
    } catch (Exception x) { Say("NOMIC", x.Message); return; }
    Say("MIC", file == null ? Mic() : "file");
    level = -1; on = true; done.Reset();
    Say("ON");
    try { ear.RecognizeAsync(RecognizeMode.Multiple); } catch (Exception x) { on = false; done.Set(); Say("OFF"); Say("ERROR", x.Message); }
  }

  static void Close() {
    if (!on) return;
    on = false;
    ear.RecognizeAsyncCancel(); done.WaitOne(3000); ear.SetInputToNull();
    Say("OFF");
  }

  static bool Voice() {
    if (voice != null) return true;
    SpeechSynthesizer s = new SpeechSynthesizer(); string best = null;
    foreach (InstalledVoice v in s.GetInstalledVoices()) {
      string c = v.VoiceInfo.Culture.Name;
      if (v.Enabled && c.StartsWith("en") && (best == null || c == "en-US")) best = v.VoiceInfo.Name;
    }
    if (best == null) { Say("NOVOICE"); return false; }
    s.SelectVoice(best); voice = s;
    return true;
  }

  // What comes out of the speakers must not count as the player talking.
  static void Aloud(ThreadStart what) {
    quiet = true;
    try { what(); if (on) Thread.Sleep(700); } finally { quiet = false; }
  }

  public static void Run() {
    int n = int.Parse(Console.In.ReadLine());
    for (int i = 0; i < n; i++) phrases.Add(Console.In.ReadLine());
    string line;
    while ((line = Console.In.ReadLine()) != null) {
      string[] a = line.Split('\t');
      try {
        if (a[0] == "OPEN") Open(null);
        else if (a[0] == "FILE") Open(a[1]);
        else if (a[0] == "CLOSE") Close();
        else if (a[0] == "SAY") { if (Voice()) { voice.Rate = int.Parse(a[1]); Aloud(delegate { voice.Speak(a[2]); }); } Say("SAID"); }
        else if (a[0] == "SAVE") { if (Voice()) { voice.SetOutputToWaveFile(a[1]); voice.Speak(a[2]); voice.SetOutputToDefaultAudioDevice(); } Say("SAID"); }
        else if (a[0] == "MINE") { if (clip != null) Aloud(delegate { using (System.Media.SoundPlayer p = new System.Media.SoundPlayer(new MemoryStream(clip))) p.PlaySync(); }); Say("SAID"); }
      } catch (Exception x) { Say("ERROR", x.Message); Say("SAID"); }
    }
    Environment.Exit(0);
  }
}
'@
[Phasmo]::Run()
