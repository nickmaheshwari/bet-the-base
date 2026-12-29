# Builds the title-screen art from assets/singles/logo.png: title_art.png (1280x720), the window and web icons (a square crop of the sign),
# and menu_art.png (main menu backdrop): the art 425px tall at the top (40px cut off above),
# grass cut from the art (same scale, tinted to match its edge) on the left, goblin_ground.png on the right, lava_river.png down the middle.
# Run: powershell -ExecutionPolicy Bypass -File tools/menu_art.ps1
param([int]$TopH = 425, [int]$Top = -40)
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Drawing.Drawing2D; using System.Drawing.Imaging;
public static class Comp {
  static Bitmap Resize(Image src, Rectangle r, int w, int h) {
    var b = new Bitmap(w, h, PixelFormat.Format32bppArgb);
    using (var g = Graphics.FromImage(b)) { g.InterpolationMode = InterpolationMode.HighQualityBicubic; g.PixelOffsetMode = PixelOffsetMode.HighQuality;
      using (var ia = new ImageAttributes()) { ia.SetWrapMode(WrapMode.TileFlipXY); g.DrawImage(src, new Rectangle(0, 0, w, h), r.X, r.Y, r.Width, r.Height, GraphicsUnit.Pixel, ia); } }
    return b;
  }
  static int[] Px(Bitmap b) { var d = b.LockBits(new Rectangle(0,0,b.Width,b.Height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
    var a = new int[b.Width*b.Height]; System.Runtime.InteropServices.Marshal.Copy(d.Scan0, a, 0, a.Length); b.UnlockBits(d); return a; }
  // mirrored tiling, so tiles meet without seams
  static int M(int v, int n) { v %= 2*n; if (v < 0) v += 2*n; return v < n ? v : 2*n-1-v; }
  static int Mix(int a, int b, double t) {
    int r = (int)(((a>>16)&255)*(1-t) + ((b>>16)&255)*t), g = (int)(((a>>8)&255)*(1-t) + ((b>>8)&255)*t), bl = (int)((a&255)*(1-t) + (b&255)*t);
    return unchecked((int)0xFF000000) | (r<<16) | (g<<8) | bl;
  }
  static double Ramp(double d, double w) { if (d <= 0) return 0; if (d >= w) return 1; double t = d / w; return t*t*(3-2*t); }
  // per-row average colour of columns [x0, x1) of a w-wide pixel array, blurred over +-r rows
  static double[][] Rows(int[] p, int w, int h, int x0, int x1, int r) {
    var raw = new double[h][];
    for (int y = 0; y < h; y++) { raw[y] = new double[3]; for (int x = x0; x < x1; x++) { int c = p[y*w + x]; raw[y][0] += (c>>16)&255; raw[y][1] += (c>>8)&255; raw[y][2] += c&255; }
      for (int i = 0; i < 3; i++) raw[y][i] /= (x1 - x0); }
    var o = new double[h][];
    for (int y = 0; y < h; y++) { o[y] = new double[3]; int n = 0;
      for (int j = Math.Max(0, y-r); j <= Math.Min(h-1, y+r); j++) { n++; for (int i = 0; i < 3; i++) o[y][i] += raw[j][i]; }
      for (int i = 0; i < 3; i++) o[y][i] /= n; }
    return o;
  }
  // tints c so a row averaging `from` averages `to` instead
  static int Tint(int c, double[] from, double[] to) {
    int r = (int)Math.Min(255, ((c>>16)&255) * to[0] / Math.Max(1, from[0])), g = (int)Math.Min(255, ((c>>8)&255) * to[1] / Math.Max(1, from[1])), b = (int)Math.Min(255, (c&255) * to[2] / Math.Max(1, from[2]));
    return unchecked((int)0xFF000000) | (r<<16) | (g<<8) | b;
  }
  public static void Run(string srcPath, string groundPath, string lavaPath, string outPath, int topH, int y0) {
    var src = new Bitmap(srcPath); src.SetResolution(96, 96); // logo.png is 300 dpi, which skews DrawImage source rects
    double k = (double)topH / src.Height; int iw = (int)Math.Round(src.Width * k), ix = (1280 - iw) / 2;
    // the grass is cut from the art and drawn at the art's own scale, so its flowers match
    // flower-free grass, tiled; flower clusters from the art are scattered over it so the tiling doesn't show
    var grass = Resize(src, new Rectangle(300, 1100, 240, 400), (int)(240*k), (int)(400*k));
    var flower = Resize(src, new Rectangle(160, 1190, 170, 160), (int)(170*k), (int)(160*k));
    var gsrc = new Bitmap(groundPath); gsrc.SetResolution(96, 96); var ash = Resize(gsrc, new Rectangle(300, 0, 1300, gsrc.Height), 780, 720);
    var lsrc = new Bitmap(lavaPath); lsrc.SetResolution(96, 96); var lava = Resize(lsrc, new Rectangle(0, 0, lsrc.Width, lsrc.Height), 80, 720);
    var art = Resize(src, new Rectangle(0, 0, src.Width, src.Height), iw, topH);
    int[] G = Px(grass), A = Px(ash), L = Px(lava), I = Px(art), F = Px(flower);
    // colour-match the fill to the art's left / right edges row by row, so there's no visible seam
    var gRows = Rows(G, grass.Width, grass.Height, 0, grass.Width, 20); var aRows = Rows(A, ash.Width, ash.Height, 0, ash.Width, 20);
    var lEdge = Rows(I, iw, topH, 0, 24, 20); var rEdge = Rows(I, iw, topH, iw-24, iw, 20);
    int lc = ix + (int)Math.Round(1260 * k), lw = lava.Width, l0 = lc - lw / 2;
    var rnd = new Random(7); var spots = new System.Collections.Generic.List<Point>();
    for (int t = 0; spots.Count < 9 && t < 2000; t++) {
      var p = new Point(rnd.Next(0, lc - 90), rnd.Next(y0 + topH - 20, 720 - flower.Height));
      if (spots.TrueForAll(q => Math.Abs(q.X - p.X) + Math.Abs(q.Y - p.Y) > 190)) spots.Add(p);
    }
    for (int t = 0; t < 2000 && spots.Count < 12; t++) { // a few beside the art too
      var p = new Point(rnd.Next(0, ix - flower.Width), rnd.Next(0, y0 + topH));
      if (spots.TrueForAll(q => Math.Abs(q.X - p.X) + Math.Abs(q.Y - p.Y) > 190)) spots.Add(p);
    }
    // grass layer: the tile, then hundreds of soft, randomly flipped splats of grass from the art on top, so no grid shows
    var splat = Resize(src, new Rectangle(0, 1340, 540, 160), (int)(540*k), (int)(160*k)); int[] S = Px(splat);
    var GL = new int[1280*720];
    for (int y = 0; y < 720; y++) for (int x = 0; x < lc; x++) GL[y*1280+x] = G[M(y, grass.Height)*grass.Width + M(x, grass.Width)];
    for (int n = 0; n < 900; n++) {
      int px = rnd.Next(-splat.Width / 2, lc), py = rnd.Next(-splat.Height / 2, 720); bool fx = rnd.Next(2) == 0, fy = rnd.Next(2) == 0;
      for (int j = 0; j < splat.Height; j++) for (int i = 0; i < splat.Width; i++) {
        int x = px + i, y = py + j; if (x < 0 || y < 0 || x >= lc || y >= 720) continue;
        double dx = (i - splat.Width / 2.0) / (splat.Width / 2.0), dy = (j - splat.Height / 2.0) / (splat.Height / 2.0);
        double a = Ramp(1 - Math.Sqrt(dx*dx + dy*dy), 0.6); if (a <= 0) continue;
        GL[y*1280+x] = Mix(GL[y*1280+x], S[(fy ? splat.Height-1-j : j)*splat.Width + (fx ? splat.Width-1-i : i)], a);
      }
    }
    var glRows = Rows(GL, 1280, 720, 0, lc, 20);
    var outB = new Bitmap(1280, 720, PixelFormat.Format32bppArgb); var o = new int[1280*720];
    for (int y = 0; y < 720; y++) for (int x = 0; x < 1280; x++) {
      int ey = Math.Max(0, Math.Min(topH - 1, y - y0)), ay = y - y0;
      int c = x < lc ? Tint(GL[y*1280+x], glRows[y], lEdge[ey])
                     : Tint(A[y*ash.Width + M(x - lc, ash.Width)], aRows[y], rEdge[ey]);
      if (x < lc) foreach (var p in spots) {
        int fx = x - p.X, fy = y - p.Y;
        if (fx < 0 || fy < 0 || fx >= flower.Width || fy >= flower.Height) continue;
        double dx = (fx - flower.Width / 2.0) / (flower.Width / 2.0), dy = (fy - flower.Height / 2.0) / (flower.Height / 2.0);
        c = Mix(c, Tint(F[fy*flower.Width + fx], glRows[y], lEdge[ey]), Ramp(1 - Math.Sqrt(dx*dx + dy*dy), 0.5));
      }
      int lx = x - l0;
      if (lx >= 0 && lx < lw) { int p = L[y*lw + lx]; c = Mix(c, p, ((p >> 24) & 255) / 255.0); }
      int ax = x - ix;
      if (ay >= 0 && ay < topH && ax >= 0 && ax < iw) c = Mix(c, I[ay*iw + ax], Math.Min(Math.Min(Ramp(ax, 30), Ramp(iw-1-ax, 30)), Ramp(topH-1-ay, 24)));
      o[y*1280+x] = c;
    }
    var d = outB.LockBits(new Rectangle(0,0,1280,720), ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
    System.Runtime.InteropServices.Marshal.Copy(o, 0, d.Scan0, o.Length); outB.UnlockBits(d);
    outB.Save(outPath, ImageFormat.Png);
  }
}
'@
$R = Join-Path $PSScriptRoot "..\assets"
[Comp]::Run("$R\singles\logo.png", "$R\map_stuff\goblin_ground.png", "$R\map_stuff\lava_river.png", "$R\sprites\menu_art.png", $TopH, $Top)
Add-Type -AssemblyName System.Drawing
$src = [System.Drawing.Image]::FromFile("$R\singles\logo.png")
$web = Join-Path $PSScriptRoot "..\web"
$sign = New-Object System.Drawing.Rectangle 872, 572, 940, 940 # the sign, in the 2688x1512 art
$all = New-Object System.Drawing.Rectangle 0, 0, $src.Width, $src.Height
foreach ($o in @(@($all, 1280, 720, "$R\sprites\title_art.png"), @($sign, 64, 64, "$R\sprites\icon64.png"), @($sign, 32, 32, "$R\sprites\icon32.png"),
                 @($sign, 16, 16, "$R\sprites\icon16.png"), @($sign, 512, 512, "$web\icon-512.png"), @($sign, 192, 192, "$web\icon-192.png"), @($sign, 180, 180, "$web\apple-touch-icon.png"))) {
  $bmp = New-Object System.Drawing.Bitmap $o[1], $o[2]
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'
  $g.DrawImage($src, (New-Object System.Drawing.Rectangle 0, 0, $o[1], $o[2]), $o[0], [System.Drawing.GraphicsUnit]::Pixel)
  $bmp.Save($o[3], [System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()
}
$src.Dispose()
