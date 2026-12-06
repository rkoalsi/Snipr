#!/usr/bin/env bash
# One-time setup: create a self-signed code-signing certificate named
# "Snipr Local Code Signing" in your login keychain.
#
# Why: macOS ties Screen Recording permission to an app's code signature. An
# ad-hoc signature changes on every rebuild, so each new build loses the
# permission even though System Settings still shows it as on. Signing with
# the same certificate every time keeps the permission across rebuilds.
#
# The certificate is only used locally by scripts/package-macos.sh. It is not
# trusted by other Macs and is not a substitute for an Apple Developer ID.
# Remove it any time in Keychain Access (search "Snipr Local Code Signing").
set -euo pipefail

NAME="Snipr Local Code Signing"
KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"

if security find-certificate -c "$NAME" "$KEYCHAIN" >/dev/null 2>&1; then
  echo "\"$NAME\" already exists in your login keychain."
  exit 0
fi

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

cat > "$TMP/cert.cnf" <<CNF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $NAME
[ext]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
CNF

/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 3650 \
  -keyout "$TMP/key.pem" -out "$TMP/cert.pem" -config "$TMP/cert.cnf" 2>/dev/null
PASS=$(/usr/bin/openssl rand -hex 16)
/usr/bin/openssl pkcs12 -export -inkey "$TMP/key.pem" -in "$TMP/cert.pem" \
  -name "$NAME" -out "$TMP/identity.p12" -passout "pass:$PASS"

# -T lets codesign use the key without a keychain prompt.
security import "$TMP/identity.p12" -k "$KEYCHAIN" -P "$PASS" -T /usr/bin/codesign >/dev/null

# Check it works by signing a throwaway copy of a system binary.
cp /usr/bin/true "$TMP/probe"
codesign --force --sign "$NAME" "$TMP/probe"
echo "Created \"$NAME\". scripts/package-macos.sh will now sign Snipr with it."
