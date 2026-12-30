#!/usr/bin/env bash
# Renders every .docx/.doc/.odt in a local directory to <name>.word.pdf with real Microsoft Word
# on a Windows machine reachable over SSH (OpenSSH server, PowerShell default shell, a user
# logged in at the console). Runs tools/word-render.ps1 through a scheduled task in that
# user's interactive session, kills Word when a file hangs (password prompts, dialogs),
# and copies the PDFs back. Files listed in LOCAL_DIR/word-render.alone get a Word session each.
# LOCAL_DIR/word-build.json records which Word made the references; a folder can't mix builds.
#
# Usage: [POLL=SECONDS] tools/word-render-remote.sh HOST LOCAL_DIR [REMOTE_DIR] [HANG_SECONDS]
set -euo pipefail

host=$1
dir=$(realpath "$2")
remote=${3:-C:\\quire\\$(basename "$dir")}
hang=${4:-180}
task=QuireRender-$(basename "$dir")
here=$(dirname "$(realpath "$0")")
rs() { ssh -o LogLevel=ERROR "$host" "$@" 2>&1 | grep -v -i -e "post-quantum" -e "store now" -e "pq.html" || true; }
rpath=${remote//\\//}

build=$(mktemp)
trap 'rm -f "$build"' EXIT
python3 "$here/references.py" current "$host" >"$build"
python3 "$here/references.py" check "$dir" "$build"
rs "New-Item -ItemType Directory -Force '$remote' | Out-Null"
scp -q -o LogLevel=ERROR "$here/word-render.ps1" "$host:C:/quire/word-render.ps1"
# Upload only files that don't have a reference PDF locally yet.
mapfile -t todo < <(find "$dir" -maxdepth 1 -type f \( -iname '*.docx' -o -iname '*.doc' -o -iname '*.odt' \) | sort |
    while read -r f; do [[ -e "${f%.*}.word.pdf" ]] || echo "$f"; done)
echo "${#todo[@]} file(s) to render"
((${#todo[@]})) || exit 0
printf '%s\0' "${todo[@]}" | xargs -0 -n 50 sh -c 'scp -q -o LogLevel=ERROR "$@" '"'$host:$rpath/'" _

[[ -e $dir/word-render.alone ]] && scp -q -o LogLevel=ERROR "$dir/word-render.alone" "$host:$rpath/"

rs "schtasks /Create /F /TN $task /SC ONCE /ST 23:59 /IT /RU \$env:USERNAME /TR 'powershell -ExecutionPolicy Bypass -WindowStyle Hidden -File C:\\quire\\word-render.ps1 $remote' | Out-Null"
start_task() { rs "schtasks /Run /TN $task | Out-Null"; }
start_task
last="" since=$(date +%s)
while true; do
    # One connection watches for up to 30 seconds. Connecting for every look filled Windows' event logs, gigabytes a day.
    state=$(rs "foreach (\$i in 1..[math]::Max(1, [int](30 / ${POLL:-15}))) { Start-Sleep ${POLL:-15}; \$t = (Get-ScheduledTask $task).State; if (\$t -ne 'Running') { break } }; \$c = Get-Content '$remote\\word-render.current' -ErrorAction SilentlyContinue; \$n = (Get-ChildItem '$remote\\*.word.pdf').Count; \"\$t|\$c|\$n\"" | tr -d '\r')
    IFS='|' read -r tstate cur n <<<"$state"
    echo "$(date +%T) $tstate pdfs=$n current=$cur"
    if [[ $tstate != Running ]]; then
        break
    fi
    if [[ $cur != "$last" ]]; then
        last=$cur since=$(date +%s)
    elif (($(date +%s) - since > hang)); then
        echo "  hung on $cur; killing Word and continuing"
        rs "schtasks /End /TN $task | Out-Null; Stop-Process -Name WINWORD -Force -ErrorAction SilentlyContinue; Add-Content '$remote\\word-render.failed' \"$cur\`thung > ${hang}s\"; Remove-Item '$remote\\word-render.current'"
        start_task
        last="" since=$(date +%s)
    fi
done
rs "Stop-Process -Name WINWORD -Force -ErrorAction SilentlyContinue"
# Word reports its own build; it has to be the one this folder was checked against.
ran=$(rs "Get-Content '$remote\\word-render.build'" | tr -d '\r')
python3 -c 'import json,sys; a,b=json.loads(sys.argv[1]),json.load(open(sys.argv[2])); sys.exit(a!=b and f"Word changed during the run: {a}, {b}")' "$ran" "$build"
scp -q -o LogLevel=ERROR "$host:$rpath/*.word.pdf" "$dir/" || true
python3 "$here/references.py" record "$dir" "$build"
scp -q -o LogLevel=ERROR "$host:$rpath/word-render.failed" "$dir/" 2>/dev/null || true
echo "done: $(find "$dir" -maxdepth 1 -name '*.word.pdf' | wc -l) reference PDF(s) in $dir"
[[ -e $dir/word-render.failed ]] && { echo "failures:"; cat "$dir/word-render.failed"; } || true
