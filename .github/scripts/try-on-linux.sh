#!/usr/bin/env bash
# Starts the app with a library of two models, waits until it has made pictures of them, and
# opens one. That needs the window, the database, a scan and the 3D viewer.
set -euo pipefail

app=$1
shot=${SHOT:-linux}
models=2
patience=90
work=$(mktemp -d)
export ASSET_LIBRARY_DATA="$work/data"
running=

# An AppImage starts the app as a program of its own. All of them are one group, and all have to
# go: the app runs only once, so a second start would only wake the first.
stop() {
  [ -n "$running" ] || return 0
  kill -- "-$running" 2>/dev/null || true
  for _ in $(seq 20); do pgrep -g "$running" >/dev/null || break; sleep 0.5; done
  kill -KILL -- "-$running" 2>/dev/null || true
  wait "$running" 2>/dev/null || true
  running=
}
trap 'stop; rm -rf "$work"' EXIT

# until_true <seconds> <command...>
until_true() {
  local end=$((SECONDS + $1)); shift
  until "$@"; do
    kill -0 "$running" 2>/dev/null || { echo "The app closed by itself."; return 1; }
    [ "$SECONDS" -lt "$end" ] || return 1
    sleep 1
  done
}
start() { setsid "$app" & running=$!; }
has_tables() { sqlite3 "$ASSET_LIBRARY_DATA/library.db" 'SELECT 1 FROM turned LIMIT 1' >/dev/null 2>&1; }
# An empty file would mean that the viewer tried and could not.
has_pictures() { [ "$(find "$ASSET_LIBRARY_DATA/pictures" -name '*-drawn*.webp' -size +0 2>/dev/null | wc -l)" -eq "$models" ]; }

mkdir -p "$work/assets"
cat > "$work/assets/pyramid.obj" <<'OBJ'
v -1 0 -1
v 1 0 -1
v 1 0 1
v -1 0 1
v 0 1.6 0
f 1 2 3 4
f 1 5 2
f 2 5 3
f 3 5 4
f 4 5 1
OBJ
# The same with a texture, which takes another way.
convert -size 128x128 pattern:checkerboard -auto-level +level-colors orange,navy "$work/assets/checks.png"
printf 'newmtl checks\nKd 1 1 1\nmap_Kd checks.png\n' > "$work/assets/textured.mtl"
{
  printf 'mtllib textured.mtl\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nvt 0.5 1\nusemtl checks\n'
  grep '^v ' "$work/assets/pyramid.obj"
  printf 'f 1/1 2/2 3/3 4/4\nf 1/1 5/5 2/2\nf 2/1 5/5 3/2\nf 3/1 5/5 4/2\nf 4/1 5/5 1/2\n'
} > "$work/assets/textured.obj"

start
until_true "$patience" has_tables || { echo "::error::The app made no database."; exit 1; }
stop
sqlite3 "$ASSET_LIBRARY_DATA/library.db" \
  "INSERT INTO libraries (id, name, created_at) VALUES (1, 'Test', 0);
   INSERT INTO roots (library_id, path) VALUES (1, '$work/assets');"

start
worked=0
until_true "$patience" has_pictures || worked=1
sleep 3
import -window root "$shot.png" || true
[ "$worked" = 0 ] || { echo "::error::The app made no pictures of the models."; exit 1; }

# To look at: the viewer with the first model.
xdotool mousemove 361 205 click --repeat 2 --delay 80 1 || true
sleep 6
import -window root "$shot-viewer.png" || true
kill -0 "$running" 2>/dev/null || { echo "::error::The app closed when a model was opened."; exit 1; }
echo "The app starts, scans and shows a model."
