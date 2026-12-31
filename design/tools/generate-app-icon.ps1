# Generates the 1024px X-MUSIC macOS app icon and complete AppIcon.iconset.
# Run from the repository root in PowerShell:
#   pwsh -File design/tools/generate-app-icon.ps1
Add-Type -AssemblyName System.Drawing

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$outDir = Join-Path $root "packaging/macos"
$iconsetDir = Join-Path $outDir "AppIcon.iconset"
New-Item -ItemType Directory -Force -Path $iconsetDir | Out-Null

function New-RoundedRectPath([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = $r * 2
    $path.AddArc($x, $y, $d, $d, 180, 90)
    $path.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $path.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $path.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $path.CloseFigure()
    return $path
}

function New-IconBitmap([int]$size) {
    $bmp = New-Object System.Drawing.Bitmap $size, $size, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)

    $s = [float]$size
    $pad = $s * 0.055
    $body = $s - ($pad * 2)
    $radius = $s * 0.225
    $path = New-RoundedRectPath $pad $pad $body $body $radius

    $bgRect = New-Object System.Drawing.RectangleF $pad, $pad, $body, $body
    $bgBrush = New-Object System.Drawing.Drawing2D.LinearGradientBrush $bgRect, `
        ([System.Drawing.Color]::FromArgb(255, 26, 21, 54)), `
        ([System.Drawing.Color]::FromArgb(255, 11, 16, 38)), 45.0
    $g.FillPath($bgBrush, $path)

    $glowRect = New-Object System.Drawing.RectangleF ($pad + $body * 0.12), ($pad + $body * 0.05), ($body * 0.76), ($body * 0.76)
    $glowBrush = New-Object System.Drawing.Drawing2D.LinearGradientBrush $glowRect, `
        ([System.Drawing.Color]::FromArgb(150, 88, 76, 255)), `
        ([System.Drawing.Color]::FromArgb(120, 37, 190, 235)), 35.0
    $glowPath = New-Object System.Drawing.Drawing2D.GraphicsPath
    $glowPath.AddEllipse($glowRect)
    $g.FillPath($glowBrush, $glowPath)

    $cx = $s * 0.5
    $cy = $s * 0.5
    $ringSpecs = @(
        @{ Rad = 0.345; Width = 0.070; C1 = @(115, 92, 255); C2 = @(61, 206, 255) },
        @{ Rad = 0.277; Width = 0.058; C1 = @(236, 112, 232); C2 = @(108, 132, 255) },
        @{ Rad = 0.213; Width = 0.052; C1 = @(77, 241, 205); C2 = @(104, 146, 255) }
    )
    foreach ($spec in $ringSpecs) {
        $r = $s * $spec.Rad
        $rect = New-Object System.Drawing.RectangleF ($cx - $r), ($cy - $r), ($r * 2), ($r * 2)
        $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush $rect, `
            ([System.Drawing.Color]::FromArgb(255, $spec.C1[0], $spec.C1[1], $spec.C1[2])), `
            ([System.Drawing.Color]::FromArgb(255, $spec.C2[0], $spec.C2[1], $spec.C2[2])), 35.0
        $penWidth = [float]($s * $spec.Width)
        $pen = New-Object System.Drawing.Pen $brush, $penWidth
        $g.DrawEllipse($pen, $rect)
        $pen.Dispose()
        $brush.Dispose()
    }

    $innerR = $s * 0.178
    $innerRect = New-Object System.Drawing.RectangleF ($cx - $innerR), ($cy - $innerR), ($innerR * 2), ($innerR * 2)
    $innerBrush = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 13, 15, 31))
    $g.FillEllipse($innerBrush, $innerRect)
    $innerPen = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(255, 220, 230, 255)), ([float]($s * 0.012))
    $g.DrawEllipse($innerPen, $innerRect)

    $triangle = New-Object System.Drawing.Drawing2D.GraphicsPath
    $p1 = New-Object System.Drawing.PointF (($cx - $s * 0.052), ($cy - $s * 0.088))
    $p2 = New-Object System.Drawing.PointF (($cx - $s * 0.052), ($cy + $s * 0.088))
    $p3 = New-Object System.Drawing.PointF (($cx + $s * 0.092), $cy)
    $triangle.AddPolygon(@($p1, $p2, $p3))
    $triangleBrush = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(250, 255, 255, 255))
    $g.FillPath($triangleBrush, $triangle)

    $pen.Dispose()
    $innerPen.Dispose()
    $innerBrush.Dispose()
    $triangleBrush.Dispose()
    $triangle.Dispose()
    $bgBrush.Dispose()
    $glowBrush.Dispose()
    $glowPath.Dispose()
    $path.Dispose()
    $g.Dispose()
    return $bmp
}

$icon = New-IconBitmap 1024
$iconPath = Join-Path $outDir "app-icon-1024.png"
$icon.Save($iconPath, [System.Drawing.Imaging.ImageFormat]::Png)
$icon.Dispose()

$iconsetSizes = @{
    "icon_16x16.png" = 16
    "icon_16x16@2x.png" = 32
    "icon_32x32.png" = 32
    "icon_32x32@2x.png" = 64
    "icon_128x128.png" = 128
    "icon_128x128@2x.png" = 256
    "icon_256x256.png" = 256
    "icon_256x256@2x.png" = 512
    "icon_512x512.png" = 512
    "icon_512x512@2x.png" = 1024
}
foreach ($entry in $iconsetSizes.GetEnumerator()) {
    $bmp = New-IconBitmap $entry.Value
    $bmp.Save((Join-Path $iconsetDir $entry.Key), [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}
Write-Host "Generated $iconPath and AppIcon.iconset"
