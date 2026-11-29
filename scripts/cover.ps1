# Builds docs/cover.png, the README's first picture and the card image on the plugin list
# (tharje.github.io/solidcraft-plugins shows it at 16:9 with object-fit: cover, about 350 px wide):
# one panel per entry, a teardrop drawing and the test print with sacrificial bridges from examples/.
# PowerShell 7 on Windows (pwsh .\scripts\cover.ps1), System.Drawing only.
#Requires -Version 7
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$out = Join-Path $root 'docs/cover.png'
$withPhoto = Join-Path $root 'examples/example_sacrificial-bridges.jpg'

$W = 1280; $H = 720
$panel = 520; $gap = 80; $top = 28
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

function Draw-Caption([string]$label, [string]$sub, [float]$x, [float]$y, [float]$w) {
    $font = New-Object System.Drawing.Font 'Segoe UI Semibold', 50, ([System.Drawing.FontStyle]::Regular), ([System.Drawing.GraphicsUnit]::Pixel)
    $size = $g.MeasureString($label, $font)
    $g.DrawString($label, $font, (New-Object System.Drawing.SolidBrush $text), ($x + ($w - $size.Width) / 2), $y)
    $font2 = New-Object System.Drawing.Font 'Segoe UI', 30, ([System.Drawing.FontStyle]::Regular), ([System.Drawing.GraphicsUnit]::Pixel)
    $size2 = $g.MeasureString($sub, $font2)
    $g.DrawString($sub, $font2, (New-Object System.Drawing.SolidBrush $arrowC), ($x + ($w - $size2.Width) / 2), ($y + $size.Height - 4))
}

$x1 = ($W - 2 * $panel - $gap) / 2
$x2 = $x1 + $panel + $gap

# Left: plate with a default and a classic 45 deg teardrop, print direction arrow.
$platePath = New-RoundRect $x1 $top $panel $panel 24
$g.FillPath((New-Object System.Drawing.SolidBrush $plate), $platePath)
$g.DrawPath((New-Object System.Drawing.Pen $plateEdge, 3), $platePath)
$ax = $x1 + 52
$arrow = New-Object System.Drawing.Pen $arrowC, 9
$arrow.StartCap = 'Round'
$g.DrawLine($arrow, $ax, $top + $panel - 50, $ax, $top + 110)
$g.FillPolygon((New-Object System.Drawing.SolidBrush $arrowC), [System.Drawing.PointF[]]@(
    (New-Object System.Drawing.PointF ($ax - 22), ($top + 114)),
    (New-Object System.Drawing.PointF ($ax + 22), ($top + 114)),
    (New-Object System.Drawing.PointF $ax, ($top + 70))))
$r = 92
$cy = $top + $panel / 2 + 50
Draw-Teardrop ($x1 + 202) $cy $r ($r * 1.05) $false
Draw-Teardrop ($x1 + 404) $cy $r ($r * [Math]::Sqrt(2)) $true

# Right: the test print with sacrificial bridges, seen from below.
Draw-Photo $withPhoto $x2 $top $panel

$capY = $top + $panel + 14
Draw-Caption 'Teardrop' 'horizontal holes' $x1 $capY $panel
Draw-Caption 'Sacrificial Bridges' 'holes above a recess' $x2 $capY $panel

$g.Dispose()
$bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
Write-Host "wrote $out"
