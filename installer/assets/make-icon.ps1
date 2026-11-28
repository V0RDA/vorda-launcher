# Собирает assets\vorda.ico (16…256 px, PNG внутри ICO) из контура куба VORDA на тёмной плашке.
# Запуск: powershell -NoProfile -ExecutionPolicy Bypass -File installer\assets\make-icon.ps1
Add-Type -AssemblyName System.Drawing
$sizes = 16, 24, 32, 48, 64, 128, 256
$pngs = foreach ($s in $sizes) {
  $bmp = New-Object System.Drawing.Bitmap $s, $s
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = 'AntiAlias'
  $g.Clear([System.Drawing.Color]::Transparent)
  $r = [single]($s * 0.22); $path = New-Object System.Drawing.Drawing2D.GraphicsPath
  $w = [single]($s - 1)
  $path.AddArc(0, 0, $r, $r, 180, 90); $path.AddArc($w - $r, 0, $r, $r, 270, 90)
  $path.AddArc($w - $r, $w - $r, $r, $r, 0, 90); $path.AddArc(0, $w - $r, $r, $r, 90, 90); $path.CloseFigure()
  $bg = New-Object System.Drawing.Drawing2D.LinearGradientBrush ([System.Drawing.Point]::new(0, 0)), ([System.Drawing.Point]::new(0, $s)), ([System.Drawing.Color]::FromArgb(255, 16, 42, 48)), ([System.Drawing.Color]::FromArgb(255, 6, 7, 10))
  $g.FillPath($bg, $path)
  # Куб из vorda-logo.svg (viewBox 64): M32 7 55 20.25v26.5L32 60 9 46.75v-26.5Z, m9 20.25 23 13.5 23-13.5M32 33.75V60
  $k = $s / 64.0; $pad = 0.1 * $s; $k = ($s - 2 * $pad) / 53.0
  function P([double]$x, [double]$y) { [System.Drawing.PointF]::new([single]($pad + ($x - 5.5) * $k), [single]($pad + ($y - 7) * $k)) }
  $pen = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(255, 91, 198, 250)), ([single][Math]::Max(1.2, 4.2 * $k))
  $pen.LineJoin = 'Round'; $pen.StartCap = 'Round'; $pen.EndCap = 'Round'
  $g.DrawPolygon($pen, [System.Drawing.PointF[]]@((P 32 7), (P 55 20.25), (P 55 46.75), (P 32 60), (P 9 46.75), (P 9 20.25)))
  $g.DrawLines($pen, [System.Drawing.PointF[]]@((P 9 20.25), (P 32 33.75), (P 55 20.25)))
  $g.DrawLine($pen, (P 32 33.75), (P 32 60))
  $ms = New-Object System.IO.MemoryStream; $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose(); , $ms.ToArray()
}
$out = New-Object System.IO.MemoryStream; $bw = New-Object System.IO.BinaryWriter $out
$bw.Write([uint16]0); $bw.Write([uint16]1); $bw.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
  $s = $sizes[$i]; $d = $pngs[$i]
  $bw.Write([byte]($s % 256)); $bw.Write([byte]($s % 256)); $bw.Write([byte]0); $bw.Write([byte]0)
  $bw.Write([uint16]1); $bw.Write([uint16]32); $bw.Write([uint32]$d.Length); $bw.Write([uint32]$offset); $offset += $d.Length
}
foreach ($d in $pngs) { $bw.Write($d) }
[IO.File]::WriteAllBytes((Join-Path $PSScriptRoot 'vorda.ico'), $out.ToArray())
"vorda.ico: $($out.Length) байт"
