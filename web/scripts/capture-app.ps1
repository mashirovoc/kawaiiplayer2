# 紹介ページ用に、アプリ (デバッグビルド) の実画面を撮る。
#   pwsh web/scripts/capture-app.ps1 -Demo <デモ音楽フォルダ> -Out <出力フォルダ>
# デモの曲・ジャケットは架空のもの (web/scripts/make-demo-library.ps1 で作る)。実際のライブラリは使わない。
param(
  [Parameter(Mandatory)] [string]$Demo,
  [Parameter(Mandatory)] [string]$Out,
  [string]$Work = "$env:TEMP\kp-capture"
)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\..\.."
$exe = "$root\dev\target\debug\kawaiiplayer2.exe"
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public class KpWin {
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
}
"@
New-Item -ItemType Directory $Out -Force | Out-Null

function Save-Window($proc, $path) {
  $proc.Refresh()
  $r = New-Object KpWin+RECT
  [KpWin]::GetWindowRect($proc.MainWindowHandle, [ref]$r) | Out-Null
  $bmp = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
  $g = [System.Drawing.Graphics]::FromImage($bmp); $dc = $g.GetHdc()
  [KpWin]::PrintWindow($proc.MainWindowHandle, $dc, 2) | Out-Null
  $g.ReleaseHdc($dc); $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()
}

function Take($name, $envs, $wait, $theme = "light", $lang = "ja", $extra = "") {
  Get-Process kawaiiplayer2 -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep -Milliseconds 800
  Remove-Item $Work -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory "$Work\a\mplayer", "$Work\l" | Out-Null
  Set-Content "$Work\a\mplayer\config.toml" "theme_mode = `"$theme`"`nvolume = 4`nlanguage = `"$lang`"`nscan_on_startup = false`n$extra"
  $env:APPDATA = "$Work\a"; $env:LOCALAPPDATA = "$Work\l"; $env:KP_DEV_FOLDER = $Demo
  foreach ($k in $envs.Keys) { Set-Item "Env:$k" $envs[$k] }
  $p = Start-Process $exe -PassThru
  Start-Sleep $wait
  Save-Window $p "$Out\$name.png"
  Stop-Process $p -Force
  foreach ($k in $envs.Keys) { Remove-Item "Env:$k" -ErrorAction SilentlyContinue }
  Write-Host "captured $name"
}

# 日本語と英語の両方を撮る (英語版のページには、英語の画面を使う)。英語は名前の後ろに -en が付く。
$eq = "[audio.eq]`nenabled = true`npreamp = -2.0`nbands = [4.0, 3.0, 2.0, 0.5, -1.0, -0.5, 1.5, 3.0, 4.0, 4.5]`n"
foreach ($lang in 'ja', 'en') {
  $s = if ($lang -eq 'en') { '-en' } else { '' }
  Take "albums$s"       @{ KP_DEV_PAGE = 'albums' } 9 'light' $lang
  Take "library-dark$s" @{ KP_DEV_PAGE = 'library'; KP_DEV_AUTOPLAY = '1' } 12 'dark' $lang
  Take "playing$s"      @{ KP_DEV_PAGE = 'library'; KP_DEV_AUTOPLAY = '1' } 12 'light' $lang
  Take "now-playing$s"  @{ KP_DEV_AUTOPLAY = '1'; KP_DEV_DETAIL = '1' } 12 'light' $lang
  Take "sound$s"        @{ KP_DEV_PAGE = 'settings'; KP_DEV_TAB = 'sound'; KP_DEV_AUTOPLAY = '1' } 12 'light' $lang $eq
  Take "theme$s"        @{ KP_DEV_PAGE = 'settings'; KP_DEV_TAB = 'theme' } 9 'light' $lang
}

# ミニウィンドウ (枠なし・常に手前)。メインウィンドウは隠れるので、プロセスの見えている窓のうち一番小さいものを撮る。
Add-Type @"
using System; using System.Collections.Generic; using System.Runtime.InteropServices;
public class KpEnum {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Rc r);
  [StructLayout(LayoutKind.Sequential)] public struct Rc { public int L, T, R, B; }
  public static IntPtr Smallest(uint pid) {
    IntPtr best = IntPtr.Zero; long bestArea = long.MaxValue;
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p != pid || !IsWindowVisible(h)) return true;
      Rc r; GetWindowRect(h, out r); long a = (long)(r.R - r.L) * (r.B - r.T);
      if (a > 10000 && a < bestArea) { best = h; bestArea = a; } return true; }, IntPtr.Zero);
    return best; }
}
"@
Get-Process kawaiiplayer2 -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 800
Remove-Item $Work -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory "$Work\a\mplayer", "$Work\l" | Out-Null
Set-Content "$Work\a\mplayer\config.toml" "theme_mode = `"dark`"`nvolume = 4`nlanguage = `"en`"`nscan_on_startup = false`n"
$env:APPDATA = "$Work\a"; $env:LOCALAPPDATA = "$Work\l"; $env:KP_DEV_FOLDER = $Demo; $env:KP_DEV_AUTOPLAY = '1'; $env:KP_DEV_MINI = '1'
$p = Start-Process $exe -PassThru
Start-Sleep 14
$h = [KpEnum]::Smallest($p.Id)
$r = New-Object KpWin+RECT
[KpWin]::GetWindowRect($h, [ref]$r) | Out-Null
$bmp = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
$g = [System.Drawing.Graphics]::FromImage($bmp); $dc = $g.GetHdc()
[KpWin]::PrintWindow($h, $dc, 2) | Out-Null
$g.ReleaseHdc($dc); $bmp.Save("$Out\mini-en.png", [System.Drawing.Imaging.ImageFormat]::Png)
Stop-Process $p -Force
foreach ($k in 'KP_DEV_AUTOPLAY', 'KP_DEV_MINI') { Remove-Item "Env:$k" -ErrorAction SilentlyContinue }
Write-Host "captured mini-en ($($r.R - $r.L)x$($r.B - $r.T))"
