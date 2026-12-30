Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public class U {
 [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
 [DllImport("user32.dll")] public static extern IntPtr FindWindow(string c, string t);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i);
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
 [StructLayout(LayoutKind.Sequential)] public struct R { public int l,t,r,b; }
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
}
"@
function Press($keys) { foreach ($k in $keys) { [U]::keybd_event($k,0,0,[UIntPtr]::Zero) }; Start-Sleep -Milliseconds 60; [array]::Reverse($keys); foreach ($k in $keys) { [U]::keybd_event($k,0,2,[UIntPtr]::Zero) }; Start-Sleep -Milliseconds 400 }
function Shot($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen(0,0,0,0,$i.Size)
  $s = New-Object System.Drawing.Bitmap $i, ([int]($b.Width*0.6)), ([int]($b.Height*0.6))
  $m = New-Object IO.MemoryStream; $s.Save($m, [System.Drawing.Imaging.ImageFormat]::Jpeg)
  $t = [Convert]::ToBase64String($m.ToArray())
  for ($p=0; $p -lt $t.Length; $p+=4000) { Write-Output "IMG $name $($t.Substring($p, [Math]::Min(4000, $t.Length-$p)))" }
}
function Tell($what) {
  $h = [U]::FindWindow([NullString]::Value, "phasmo overlay"); $r = New-Object U+R; [void][U]::GetWindowRect($h, [ref]$r)
  $f = New-Object Text.StringBuilder 100; [void][U]::GetWindowText([U]::GetForegroundWindow(), $f, 100)
  Write-Output "SAY $what overlay=$h visible=$([U]::IsWindowVisible($h)) ex=$('{0:x}' -f [U]::GetWindowLong($h,-20)) rect=$($r.l),$($r.t),$($r.r),$($r.b) front=$f"
}

$env:PHASMO_SAMPLE = "1"
$p = Start-Process target/release/phasmo.exe -ArgumentList sample -PassThru -RedirectStandardError err.txt
Start-Sleep 8
Tell "no game"
$code = 'Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $f = New-Object Windows.Forms.Form; $f.Text="Phasmophobia"; $f.FormBorderStyle="None"; $f.StartPosition="Manual"; $f.Bounds=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $f.BackColor=[Drawing.Color]::SaddleBrown; $f.Add_Shown({$f.Activate()}); [Windows.Forms.Application]::Run($f)'
$game = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-EncodedCommand', ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code)))
Start-Sleep 7
Tell "game open, no key pressed"; Shot "auto"
Press @(0x70); Press @(0x11,0x12,0x31); Start-Sleep 1; Shot "hunt"
Press @(0x11,0x12,0x4A); Start-Sleep 2; Shot "journal"
Press @(0x11,0x12,0x4A)
[void][U]::ShowWindow([U]::FindWindow([NullString]::Value, "phasmo"), 6); Start-Sleep 3
Tell "phasmo minimized"
Press @(0x11,0x12,0x52); Press @(0x11,0x12,0x52); Start-Sleep 2; Tell "switched off"
Press @(0x11,0x12,0x52); Start-Sleep 2; Tell "on again"; Shot "again"
$n = Start-Process notepad -PassThru; Start-Sleep 4; Tell "other window in front"
Write-Output "SAY exited=$($p.HasExited)"
Stop-Process $p, $game, $n -Force -ErrorAction SilentlyContinue
Get-Content err.txt | ForEach-Object { "ERR $_" }
