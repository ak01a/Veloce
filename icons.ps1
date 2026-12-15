# Package the supplied logo into multiple Windows icon sizes.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$logo = [Drawing.Image]::FromFile("$PSScriptRoot/ui/veloce.png")
$memory = [IO.MemoryStream]::new()
$writer = [IO.BinaryWriter]::new($memory)
try {
    $sizes = @(16, 24, 32, 48, 64, 128, 256)
    $writer.Write([uint16]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]$sizes.Count)
    $offset = 6 + 16 * $sizes.Count
    $frames = [Collections.Generic.List[byte[]]]::new()
    foreach ($n in $sizes) {
        $bitmap = [Drawing.Bitmap]::new($n,$n)
        $graphics = [Drawing.Graphics]::FromImage($bitmap)
        $png = [IO.MemoryStream]::new()
        try {
            $graphics.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $graphics.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::HighQuality
            $graphics.DrawImage($logo,0,0,$n,$n)
            $bitmap.Save($png,[Drawing.Imaging.ImageFormat]::Png)
            $frames.Add($png.ToArray())
            if ($n -eq 128) { [IO.File]::WriteAllBytes("$PSScriptRoot/ui/app-icon.png",$png.ToArray()) }
            $writer.Write([byte]($n % 256))
            $writer.Write([byte]($n % 256))
            $writer.Write([uint16]0)
            $writer.Write([uint16]1)
            $writer.Write([uint16]32)
            $writer.Write([uint32]$png.Length)
            $writer.Write([uint32]$offset)
            $offset += $png.Length
        } finally { $graphics.Dispose(); $bitmap.Dispose(); $png.Dispose() }
    }
    foreach ($frame in $frames) { $writer.Write($frame) }
    [IO.File]::WriteAllBytes("$PSScriptRoot/ui/veloce.ico",$memory.ToArray())
} finally { $logo.Dispose(); $writer.Dispose(); $memory.Dispose() }
