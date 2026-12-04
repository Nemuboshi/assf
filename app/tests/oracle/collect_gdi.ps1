# Collect classic VSFilter/GDI font-selection goldens with native GDI.
#
# The C# P/Invoke below is an independent caller of CreateFontIndirectW /
# GetTextFaceW (the same Win32 calls xy-VSFilter's Renderer.cpp makes), not a
# wrapper around ASSF's Rust helper. Run from app/:
#   pwsh -File tests/oracle/collect_gdi.ps1

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$goldenDir = Join-Path $root 'tests/golden/gdi'
New-Item -ItemType Directory -Force $goldenDir | Out-Null

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class GdiProbe {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct LOGFONTW {
        public int lfHeight;
        public int lfWidth;
        public int lfEscapement;
        public int lfOrientation;
        public int lfWeight;
        public byte lfItalic;
        public byte lfUnderline;
        public byte lfStrikeOut;
        public byte lfCharSet;
        public byte lfOutPrecision;
        public byte lfClipPrecision;
        public byte lfQuality;
        public byte lfPitchAndFamily;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)]
        public string lfFaceName;
    }

    [DllImport("gdi32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr CreateFontIndirectW(ref LOGFONTW lf);

    [DllImport("gdi32.dll")]
    private static extern IntPtr CreateCompatibleDC(IntPtr hdc);

    [DllImport("gdi32.dll")]
    private static extern IntPtr SelectObject(IntPtr hdc, IntPtr obj);

    [DllImport("gdi32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetTextFaceW(IntPtr hdc, int count, StringBuilder name);

    [DllImport("gdi32.dll")]
    private static extern bool DeleteObject(IntPtr obj);

    [DllImport("gdi32.dll")]
    private static extern bool DeleteDC(IntPtr hdc);

    public static string Select(string family, byte charset, int weight, bool italic) {
        var lf = new LOGFONTW {
            lfHeight = -48,
            lfWeight = weight,
            lfItalic = (byte)(italic ? 1 : 0),
            lfCharSet = charset,
            lfOutPrecision = 4,
            lfClipPrecision = 0,
            lfQuality = 4,
            lfPitchAndFamily = 0,
            lfFaceName = family,
        };
        var hdc = CreateCompatibleDC(IntPtr.Zero);
        if (hdc == IntPtr.Zero) return "";
        var font = CreateFontIndirectW(ref lf);
        if (font == IntPtr.Zero) { DeleteDC(hdc); return ""; }
        var previous = SelectObject(hdc, font);
        var name = new StringBuilder(128);
        var ok = GetTextFaceW(hdc, name.Capacity, name);
        SelectObject(hdc, previous);
        DeleteObject(font);
        DeleteDC(hdc);
        return ok > 0 ? name.ToString() : "";
    }
}
'@

function Charset([int]$encoding) {
    switch ($encoding) {
        0 { 0 } 1 { 1 } 2 { 2 } 128 { 128 } 129 { 129 } 130 { 130 }
        134 { 134 } 136 { 136 } 161 { 161 } 162 { 162 } 163 { 163 }
        177 { 177 } 178 { 178 } 186 { 186 } 204 { 204 } 222 { 222 }
        238 { 238 } 255 { 255 }
        default { 1 }
    }
}

$cases = @(
    @{ case = 'arial_regular'; family = 'Arial'; bold = $false; italic = $false; encoding = 1 },
    @{ case = 'arial_bold'; family = 'Arial'; bold = $true; italic = $false; encoding = 1 },
    @{ case = 'arial_bold_italic'; family = 'Arial'; bold = $true; italic = $true; encoding = 1 },
    @{ case = 'yahei_ui'; family = 'Microsoft YaHei UI'; bold = $false; italic = $false; encoding = 1 },
    @{ case = 'simhei_gb2312'; family = 'SimHei'; bold = $false; italic = $false; encoding = 134 },
    @{ case = 'missing_arial_cyrillic'; family = 'ZZZ Definitely Not A Font 9000'; bold = $false; italic = $false; encoding = 204 }
)

foreach ($entry in $cases) {
    $charset = Charset $entry.encoding
    $actual = [GdiProbe]::Select($entry.family, [byte]$charset, $(if ($entry.bold) { 700 } else { 400 }), [bool]$entry.italic)
    $record = [ordered]@{
        case = $entry.case
        requested = $entry.family
        bold = $entry.bold
        italic = $entry.italic
        encoding = $entry.encoding
        charset = $charset
        actual = $actual
        os = [System.Environment]::OSVersion.VersionString
    }
    $path = Join-Path $goldenDir ($entry.case + '.json')
    $record | ConvertTo-Json -Depth 4 | Set-Content -Path $path -Encoding utf8NoBOM
    Write-Output ("{0} -> {1}" -f $entry.case, $actual)
}
