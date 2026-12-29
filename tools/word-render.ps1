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
# Files named in <dir>\word-render.alone (one per line) get a Word session of their own: the first document that
# names a missing font decides its replacement for the whole session. The build that rendered goes to
# <dir>\word-render.build.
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

$Alone = @{}
if (Test-Path "$FullDir\word-render.alone") { Get-Content "$FullDir\word-render.alone" -Encoding UTF8 | ForEach-Object { $Alone[$_] = $true } }

function Start-Word {
    $w = New-Object -ComObject Word.Application
    $w.Visible = $false
    $w.DisplayAlerts = 0
    $w.AutomationSecurity = 3 # msoAutomationSecurityForceDisable: never run macros
    $w
}
# Word turns calls away while it is busy (RPC_E_CALL_REJECTED), which happens early in a session.
function Invoke-Word($Call) {
    for ($try = 1; ; $try++) {
        try { return (& $Call) } catch {
            if ($try -ge 20 -or "$_" -notmatch '0x80010001') { throw }
            Start-Sleep -Milliseconds 500
        }
    }
}
function Stop-Word($w) {
    try { $w.Quit($false) } catch {} # it may have crashed
    [System.Runtime.InteropServices.Marshal]::FinalReleaseComObject($w) | Out-Null
    $script:Doc = $null; [GC]::Collect(); [GC]::WaitForPendingFinalizers() # Word stays while a document is referenced
    # The next session must be a new process, and Word often stays behind after Quit.
    for ($i = 0; $i -lt 5 -and (Get-Process WINWORD -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 100 }
    Stop-Process -Name WINWORD -Force -ErrorAction SilentlyContinue
}

$Word = Start-Word
$Os = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
@{ word = (Get-Item "$($Word.Path)\WINWORD.EXE").VersionInfo.FileVersion; windows = "$($Os.CurrentBuildNumber).$($Os.UBR)" } |
    ConvertTo-Json -Compress | Set-Content -Path (Join-Path $FullDir "word-render.build") -Encoding ASCII
$Used = $false # has this session opened a document?

try {
    # The files that need no session of their own go first, together.
    foreach ($f in @($Todo | Where-Object { -not $Alone[$_.Name] }) + @($Todo | Where-Object { $Alone[$_.Name] })) {
        if ($Alone[$f.Name] -and $Used) { Stop-Word $Word; $Word = Start-Word }
        $Used = $true
        $OutPdf = [System.IO.Path]::ChangeExtension($f.FullName, ".word.pdf")
        Set-Content -Path $Current -Value $f.Name
        Write-Host "Word -> $OutPdf"
        try {
            # Open(FileName, ConfirmConversions, ReadOnly, AddToRecentFiles). Don't pass a dummy
            # PasswordDocument: Word then returns null for every unprotected file.
            $Doc = Invoke-Word { $Word.Documents.Open($f.FullName, $false, $true, $false) }
            if ($null -eq $Doc) { throw "Word returned no document" }
            try {
                # 17 = wdExportFormatPDF
                Invoke-Word { $Doc.ExportAsFixedFormat($OutPdf, 17) }
            } finally {
                Invoke-Word { $Doc.Close($false) }
            }
        } catch {
            Add-Content -Path $Failed -Value ("{0}`t{1}" -f $f.Name, ($_.Exception.Message -replace "\s+", " "))
            Write-Host "FAILED $($f.Name): $($_.Exception.Message)"
        }
    }
} finally {
    Remove-Item $Current -ErrorAction SilentlyContinue
    Stop-Word $Word
}
