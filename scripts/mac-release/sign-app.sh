#!/bin/sh
# Signs Harness.app on Linux with the release certificate and the hardened runtime, then checks what it signed.
# Usage: sign-app.sh <Harness.app>, with CERTIFICATE (the .p12 in base64) and CERTIFICATE_PASSWORD set.
set -eu
app=$1
root=$(cd "$(dirname "$0")/../.." && pwd)
secrets=$(mktemp -d)
trap 'rm -rf "$secrets"' EXIT
printf %s "$CERTIFICATE" | base64 --decode > "$secrets/certificate.p12"
printf %s "$CERTIFICATE_PASSWORD" > "$secrets/password"

entitlements=$root/src-tauri/Entitlements.plist
rcodesign sign --p12-file "$secrets/certificate.p12" --p12-password-file "$secrets/password" \
  --code-signature-flags runtime --code-signature-flags Contents/MacOS/harness-command:runtime \
  --entitlements-xml-file "$entitlements" --entitlements-xml-file "Contents/MacOS/harness-command:$entitlements" \
  "$app"

# Signed with the certificate, not ad hoc (an ad-hoc release would make every Mac ask for its permissions again), and
# with the microphone entitlement, without which the hardened runtime hands dictation silent audio.
for binary in harness harness-command; do
  signature=$(rcodesign print-signature-info "$app/Contents/MacOS/$binary")
  echo "$signature" | grep -q 'Harness Self-Signed Code Signing'
  echo "$signature" | grep -q 'com.apple.security.device.audio-input'
done
# Claude Code runs harness-command as each session's status line and hooks: it must not load the app's window libraries.
if grep -aqE '(AppKit|WebKit)\.framework' "$app/Contents/MacOS/harness-command"; then
  echo "::error::harness-command links AppKit or WebKit."
  exit 1
fi
