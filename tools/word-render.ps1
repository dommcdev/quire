# Renders every .docx in a directory to <name>.word.pdf using real Microsoft Word
# on Windows (COM automation, ExportAsFixedFormat).
#
# Usage (PowerShell on Windows):
#   .\tools\word-render.ps1 tests\compat

param(
    [Parameter(Mandatory = $true)]
    [string]$Dir
)

$ErrorActionPreference = "Stop"
$FullDir = (Resolve-Path $Dir).Path
$Files = Get-ChildItem -Path $FullDir -Filter "*.docx" | Sort-Object Name

if ($Files.Count -eq 0) {
    Write-Host "No .docx files found in $FullDir"
    exit 1
}

$Word = New-Object -ComObject Word.Application
$Word.Visible = $false
$Word.DisplayAlerts = 0

try {
    foreach ($f in $Files) {
        $OutPdf = [System.IO.Path]::ChangeExtension($f.FullName, ".word.pdf")
        Write-Host "Word -> $OutPdf"
        $Doc = $Word.Documents.Open($f.FullName, $false, $true)
        try {
            # 17 = wdExportFormatPDF
            $Doc.ExportAsFixedFormat($OutPdf, 17)
        } finally {
            $Doc.Close($false)
        }
    }
} finally {
    $Word.Quit($false)
    [System.Runtime.InteropServices.Marshal]::ReleaseComObject($Word) | Out-Null
}
