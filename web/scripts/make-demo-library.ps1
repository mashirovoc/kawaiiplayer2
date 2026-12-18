param([Parameter(Mandatory)][string]$Out)
# 紹介ページ用の架空のデモ音楽ライブラリ (曲名・アーティスト・ジャケットはすべて架空)。
$out = $Out
Remove-Item $out -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory $out | Out-Null
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @"
using System; using System.IO; using System.Text; using System.Drawing; using System.Drawing.Drawing2D;
public static class Demo {
  static void Chunk(BinaryWriter w, string id, string val){ var b=Encoding.UTF8.GetBytes(val+"\0"); w.Write(Encoding.ASCII.GetBytes(id)); w.Write(b.Length); w.Write(b); if(b.Length%2==1) w.Write((byte)0); }
  public static void Wav(string path,string title,string artist,string album,int track,int secs,double root){
    int sr=11025; int n=sr*secs; var ms=new MemoryStream(); var w=new BinaryWriter(ms);
    double[] pent={0,2,4,7,9,12,9,7}; var rnd=new Random(track*7+(int)root);
    var data=new short[n];
    double step=0.28+rnd.NextDouble()*0.12; int note=-1; double ph=0, ph2=0, f=0;
    for(int i=0;i<n;i++){ double t=(double)i/sr; int k=(int)(t/step); if(k!=note){note=k; f=root*Math.Pow(2,pent[(k+track)%pent.Length]/12.0);}
      double env=Math.Exp(-((t%step))*4.5); ph+=2*Math.PI*f/sr; ph2+=2*Math.PI*(root/2)/sr;
      double s=0.35*Math.Sin(ph)*env+0.12*Math.Sin(ph*2)*env+0.10*Math.Sin(ph2);
      data[i]=(short)(s*9000); }
    var info=new MemoryStream(); var iw=new BinaryWriter(info);
    iw.Write(Encoding.ASCII.GetBytes("INFO")); Chunk(iw,"INAM",title); Chunk(iw,"IART",artist); Chunk(iw,"IPRD",album); Chunk(iw,"ITRK",track.ToString()); Chunk(iw,"ICRD","2026");
    var ib=info.ToArray();
    w.Write(Encoding.ASCII.GetBytes("RIFF")); w.Write(4+24+8+n*2+8+ib.Length); w.Write(Encoding.ASCII.GetBytes("WAVE"));
    w.Write(Encoding.ASCII.GetBytes("fmt ")); w.Write(16); w.Write((short)1); w.Write((short)1); w.Write(sr); w.Write(sr*2); w.Write((short)2); w.Write((short)16);
    w.Write(Encoding.ASCII.GetBytes("data")); w.Write(n*2); foreach(var s in data) w.Write(s);
    w.Write(Encoding.ASCII.GetBytes("LIST")); w.Write(ib.Length); w.Write(ib);
    File.WriteAllBytes(path, ms.ToArray()); }
  public static void Cover(string path,Color a,Color b,Color c,int seed){
    int S=600; using(var bmp=new Bitmap(S,S)) using(var g=Graphics.FromImage(bmp)){ g.SmoothingMode=SmoothingMode.AntiAlias;
      using(var br=new LinearGradientBrush(new Point(0,0),new Point(S,S),a,b)) g.FillRectangle(br,0,0,S,S);
      var r=new Random(seed);
      for(int i=0;i<5;i++){ int d=120+r.Next(260); int x=r.Next(S)-d/3, y=r.Next(S)-d/3; using(var br=new SolidBrush(Color.FromArgb(70+r.Next(60),c))) g.FillEllipse(br,x,y,d,d); }
      using(var br=new SolidBrush(Color.FromArgb(235,255,255,255))) g.FillEllipse(br,S/2-70,S/2-70,140,140);
      using(var br=new SolidBrush(a)) g.FillEllipse(br,S/2-22,S/2-22,44,44);
      bmp.Save(path,System.Drawing.Imaging.ImageFormat.Jpeg); } }
}
"@
$albums = @(
 @{n="Strawberry Rain";a="Luna Pastel";c=@("#FFB3D1","#C9B6FF","#FFFFFF");r=220;t=@("Pink Umbrella","Puddle Dance","Soft Thunder","Cherry Window","Rainbow After")},
 @{n="Pixel Lullaby";a="Candy Orbit";c=@("#B9E4FF","#D4C2FF","#FFE3F1");r=262;t=@("Level Select","Sleepy Boss","Save Point","Coin Cloud","Credits Roll")},
 @{n="Midnight Soda";a="Soda Float";c=@("#7EE0D5","#8EA2FF","#FFFFFF");r=196;t=@("Fizz","Neon Straw","Ice Cubes","Last Bus Home","Bubble Moon")},
 @{n="Cotton Cloud";a="Mochi Beats";c=@("#FFD6C2","#FFB3D1","#FFFFFF");r=247;t=@("Marshmallow","Warm Blanket","Sunday Nap","Tiny Kettle","Dreamy Loop")},
 @{n="Starlight Arcade";a="Neon Sprinkle";c=@("#B79CFF","#6FD3FF","#FFF1A8");r=233;t=@("Insert Heart","Star Counter","High Score","Glow Stick","Encore")},
 @{n="Sugar Signal";a="Milky Way Radio";c=@("#E7D9FF","#FFC2E0","#9FE7F5");r=208;t=@("Static Candy","Tower Lights","Frequency","Late Broadcast","Signal Fade")}
)
$i = 0
foreach ($al in $albums) {
  $d = "$out\$($al.a)\$($al.n)"
  New-Item -ItemType Directory $d -Force | Out-Null
  $cc = @($al.c | ForEach-Object { [System.Drawing.ColorTranslator]::FromHtml($_) })
  [Demo]::Cover("$d\cover.jpg", $cc[0], $cc[1], $cc[2], $i)
  $tn = 1
  foreach ($t in $al.t) {
    $secs = 150 + (($tn * 37 + $i * 23) % 90)
    [Demo]::Wav("$d\$('{0:00}' -f $tn) $t.wav", $t, $al.a, $al.n, $tn, $secs, $al.r)
    $tn++
  }
  $i++
}
"{0:N0} MB" -f ((Get-ChildItem $out -Recurse -File | Measure-Object Length -Sum).Sum / 1MB)
