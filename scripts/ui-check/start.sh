#!/bin/sh
# Start the isolated debug build against the local check page. See README.md.
cd "$(dirname "$0")/../.." || exit 1
export WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=0"
export KANCOLLE_BROWSER_TEST_URL="http://127.0.0.1:${UI_CHECK_PORT:-19590}/"
# --built: the executable of `tauri build --debug`, with the bundled pages.
[ "$1" = --built ] && exec src-tauri/target/debug/kancolle-browser.exe
exec npm run tauri dev -- --no-watch --config '{"identifier":"com.eo.kancolle-browser.uitest"}'
