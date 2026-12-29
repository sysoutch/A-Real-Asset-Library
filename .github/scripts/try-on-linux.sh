#!/usr/bin/env bash
# Starts the app with a library of one model, and waits until it has made a picture of it.
# That needs the window, the database, a scan and the 3D viewer.
set -euo pipefail

app=$1
shot=${SHOT:-linux.png}
patience=90
work=$(mktemp -d)
export ASSET_LIBRARY_DATA="$work/data"
running=

stop() { [ -z "$running" ] || { kill "$running" 2>/dev/null || true; wait "$running" 2>/dev/null || true; running=; }; }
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
start() { "$app" & running=$!; }
has_tables() { sqlite3 "$ASSET_LIBRARY_DATA/library.db" 'SELECT 1 FROM turned LIMIT 1' >/dev/null 2>&1; }
# An empty file would mean that the viewer tried and could not.
has_picture() { [ -n "$(find "$ASSET_LIBRARY_DATA/pictures" -name '*-drawn*.webp' -size +0 2>/dev/null)" ]; }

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

start
until_true "$patience" has_tables || { echo "::error::The app made no database."; exit 1; }
stop
sqlite3 "$ASSET_LIBRARY_DATA/library.db" \
  "INSERT INTO libraries (id, name, created_at) VALUES (1, 'Test', 0);
   INSERT INTO roots (library_id, path) VALUES (1, '$work/assets');"

start
worked=0
until_true "$patience" has_picture || worked=1
sleep 3
import -window root "$shot" || true
[ "$worked" = 0 ] || { echo "::error::The app made no picture of a model."; exit 1; }
echo "The app starts, scans and shows a model."
