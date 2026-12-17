# Renders every .docx/.doc/.odt in a directory to <name>.word.pdf using real Microsoft Word
# on Windows (COM automation, ExportAsFixedFormat).
#
# Usage (PowerShell on Windows):
#   .\tools\word-render.ps1 tests\compat
#
# Already-rendered files are skipped, so the script can be re-run after an interruption.
# The file being rendered is written to <dir>\word-render.current and failures are
# appended to <dir>\word-render.failed (which are skipped on later runs), so a watchdog
# can kill a hung WINWORD.EXE and simply re-run the script.
#
# Word must run in an interactive desktop session: over plain SSH (session 0) Documents.Open
# silently returns null. tools/word-render-remote.sh drives this script from Linux through a
# scheduled task in the logged-in user's session.

param(
    [Parameter(Mandatory = $true)]
    [string]$Dir
)

$ErrorActionPreference = "Stop"
$FullDir = (Resolve-Path $Dir).Path
$Current = Join-Path $FullDir "word-render.current"
$Failed = Join-Path $FullDir "word-render.failed"
$Skip = @{}
if (Test-Path $Failed) { Get-Content $Failed | ForEach-Object { $Skip[($_ -split "`t")[0]] = $true } }

$Files = Get-ChildItem -Path $FullDir -File | Where-Object { $_.Extension -in ".docx", ".doc", ".odt" -and -not $_.Name.StartsWith('~$') } | Sort-Object Name
$Todo = $Files | Where-Object { -not $Skip[$_.Name] -and -not (Test-Path ([System.IO.Path]::ChangeExtension($_.FullName, ".word.pdf"))) }

if ($Todo.Count -eq 0) {
    Write-Host "Nothing to render in $FullDir"
    exit 0
}

$Word = New-Object -ComObject Word.Application
$Word.Visible = $false
$Word.DisplayAlerts = 0
$Word.AutomationSecurity = 3 # msoAutomationSecurityForceDisable: never run macros

try {
    foreach ($f in $Todo) {
        $OutPdf = [System.IO.Path]::ChangeExtension($f.FullName, ".word.pdf")
        Set-Content -Path $Current -Value $f.Name
        Write-Host "Word -> $OutPdf"
        try {
            # Open(FileName, ConfirmConversions, ReadOnly, AddToRecentFiles). Don't pass a dummy
            # PasswordDocument: Word then returns null for every unprotected file.
            $Doc = $Word.Documents.Open($f.FullName, $false, $true, $false)
            if ($null -eq $Doc) { throw "Word returned no document" }
            try {
                # 17 = wdExportFormatPDF
                $Doc.ExportAsFixedFormat($OutPdf, 17)
            } finally {
                $Doc.Close($false)
            }
        } catch {
            Add-Content -Path $Failed -Value ("{0}`t{1}" -f $f.Name, ($_.Exception.Message -replace "\s+", " "))
            Write-Host "FAILED $($f.Name): $($_.Exception.Message)"
        }
    }
} finally {
    Remove-Item $Current -ErrorAction SilentlyContinue
    $Word.Quit($false)
    [System.Runtime.InteropServices.Marshal]::ReleaseComObject($Word) | Out-Null
}
