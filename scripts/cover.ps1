# Builds docs/cover.png, the README's first picture and the card image on the plugin list:
# a teardrop drawing next to the two test prints from examples/ (without / with sacrificial bridges).
# Windows PowerShell 5.1, System.Drawing only.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$out = Join-Path $root 'docs/cover.png'
$withPhoto = Join-Path $root 'examples/example_sacrificial-bridges.jpg'
$withoutPhoto = Join-Path $root 'examples/example_sacrificial-bridges_reference.jpg'

$W = 1200; $H = 500
$panel = 360; $gap = 30; $top = 30
$bg = [System.Drawing.ColorTranslator]::FromHtml('#f4f6f9')
$plate = [System.Drawing.ColorTranslator]::FromHtml('#c5ccd8')
$plateEdge = [System.Drawing.ColorTranslator]::FromHtml('#8e99aa')
$hole = [System.Drawing.ColorTranslator]::FromHtml('#333b49')
$orange = [System.Drawing.ColorTranslator]::FromHtml('#f0881c')
$blue = [System.Drawing.ColorTranslator]::FromHtml('#4a90e2')
$ghost = [System.Drawing.ColorTranslator]::FromHtml('#9aa7b8')
$arrowC = [System.Drawing.ColorTranslator]::FromHtml('#5a6577')
$text = [System.Drawing.ColorTranslator]::FromHtml('#333b49')
$red = [System.Drawing.ColorTranslator]::FromHtml('#d64545')
$green = [System.Drawing.ColorTranslator]::FromHtml('#2e9e5b')

$bmp = New-Object System.Drawing.Bitmap $W, $H
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.SmoothingMode = 'AntiAlias'
$g.InterpolationMode = 'HighQualityBicubic'
$g.PixelOffsetMode = 'HighQuality'
$g.TextRenderingHint = 'AntiAliasGridFit'
$g.Clear($bg)

function New-RoundRect([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = 2 * $r
    $p.AddArc($x, $y, $d, $d, 180, 90)
    $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $p.CloseFigure()
    $p
}

# Teardrop with tip h above the centre (screen y points down, GDI+ angles run clockwise from +x).
function Draw-Teardrop([float]$cx, [float]$cy, [float]$r, [float]$h, [bool]$showCircle) {
    $phi = [Math]::Acos($r / $h) * 180 / [Math]::PI
    $rad = $phi * [Math]::PI / 180
    $left = New-Object System.Drawing.PointF ($cx - $r * [Math]::Sin($rad)), ($cy - $r * [Math]::Cos($rad))
    $tip = New-Object System.Drawing.PointF $cx, ($cy - $h)
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $p.AddArc($cx - $r, $cy - $r, 2 * $r, 2 * $r, 270 + $phi, 360 - 2 * $phi)
    $p.AddLine($left, $tip)
    $p.CloseFigure()
    $g.FillPath((New-Object System.Drawing.SolidBrush $hole), $p)
    if ($showCircle) {
        $pen = New-Object System.Drawing.Pen $ghost, 3
        $pen.DashPattern = [single[]](2, 1.5)
        $g.DrawArc($pen, $cx - $r, $cy - $r, 2 * $r, 2 * $r, 270 - $phi, 2 * $phi)
    }
    $axis = New-Object System.Drawing.Pen $blue, 4
    $axis.DashPattern = [single[]](2.5, 1.5)
    $g.DrawLine($axis, $cx, $cy, $cx, $cy - $h + 6)
    $g.FillEllipse((New-Object System.Drawing.SolidBrush $blue), $cx - 6, $cy - 6, 12, 12)
    $edge = New-Object System.Drawing.Pen $orange, 6
    $edge.LineJoin = 'Round'
    $g.DrawPath($edge, $p)
}

function Draw-Photo([string]$path, [float]$x, [float]$y, [float]$size) {
    $img = [System.Drawing.Image]::FromFile($path)
    $s = [Math]::Min($img.Width, $img.Height)
    $src = New-Object System.Drawing.RectangleF (($img.Width - $s) / 2), (($img.Height - $s) / 2), $s, $s
    $dst = New-Object System.Drawing.RectangleF $x, $y, $size, $size
    $clip = New-RoundRect $x $y $size $size 18
    $g.SetClip($clip)
    $g.DrawImage($img, $dst, $src, [System.Drawing.GraphicsUnit]::Pixel)
    $g.ResetClip()
    $img.Dispose()
}

function Draw-Caption([string]$label, [float]$x, [float]$y, [float]$w, [string]$mark) {
    $font = New-Object System.Drawing.Font 'Segoe UI Semibold', 24, ([System.Drawing.FontStyle]::Regular), ([System.Drawing.GraphicsUnit]::Pixel)
    $size = $g.MeasureString($label, $font)
    $markW = if ($mark) { 34 } else { 0 }
    $tx = $x + ($w - $size.Width - $markW) / 2 + $markW
    $cy = $y + $size.Height / 2
    if ($mark -eq 'no') {
        $pen = New-Object System.Drawing.Pen $red, 5; $pen.StartCap = 'Round'; $pen.EndCap = 'Round'
        $mx = $tx - 30
        $g.DrawLine($pen, $mx, $cy - 9, $mx + 18, $cy + 9)
        $g.DrawLine($pen, $mx, $cy + 9, $mx + 18, $cy - 9)
    } elseif ($mark -eq 'yes') {
        $pen = New-Object System.Drawing.Pen $green, 5; $pen.StartCap = 'Round'; $pen.EndCap = 'Round'; $pen.LineJoin = 'Round'
        $mx = $tx - 32
        $g.DrawLines($pen, [System.Drawing.PointF[]]@(
            (New-Object System.Drawing.PointF $mx, $cy),
            (New-Object System.Drawing.PointF ($mx + 7), ($cy + 8)),
            (New-Object System.Drawing.PointF ($mx + 22), ($cy - 10))))
    }
    $g.DrawString($label, $font, (New-Object System.Drawing.SolidBrush $text), $tx, $y)
}

# Panel 1: plate with a default and a classic 45 deg teardrop, print direction arrow.
$x1 = $gap
$platePath = New-RoundRect $x1 $top $panel $panel 18
$g.FillPath((New-Object System.Drawing.SolidBrush $plate), $platePath)
$g.DrawPath((New-Object System.Drawing.Pen $plateEdge, 3), $platePath)
$ax = $x1 + 42
$arrow = New-Object System.Drawing.Pen $arrowC, 7
$arrow.StartCap = 'Round'
$g.DrawLine($arrow, $ax, $top + $panel - 40, $ax, $top + 90)
$g.FillPolygon((New-Object System.Drawing.SolidBrush $arrowC), [System.Drawing.PointF[]]@(
    (New-Object System.Drawing.PointF ($ax - 18), ($top + 94)),
    (New-Object System.Drawing.PointF ($ax + 18), ($top + 94)),
    (New-Object System.Drawing.PointF $ax, ($top + 58))))
$r = 64
$cy = $top + $panel / 2 + 30
Draw-Teardrop ($x1 + 148) $cy $r ($r * 1.05) $false
Draw-Teardrop ($x1 + 290) $cy $r ($r * [Math]::Sqrt(2)) $true

# Panels 2 and 3: the test prints, seen from below.
$x2 = $x1 + $panel + $gap + 15
$x3 = $x2 + $panel + $gap
Draw-Photo $withoutPhoto $x2 $top $panel
Draw-Photo $withPhoto $x3 $top $panel

$capY = $top + $panel + 30
Draw-Caption 'Teardrop' $x1 $capY $panel ''
Draw-Caption 'without bridges' $x2 $capY $panel 'no'
Draw-Caption 'Sacrificial Bridges' $x3 $capY $panel 'yes'

$g.Dispose()
$bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
Write-Host "wrote $out"
