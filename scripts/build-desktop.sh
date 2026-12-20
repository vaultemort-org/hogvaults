#!/bin/bash
# ./scripts/run-dev-env-docker.sh shell ./scripts/build-desktop.sh

# stop on error
set -euo pipefail

cd "$(dirname "$0")/.."
export NODE_OPTIONS=--max-old-space-size=6144

MACOS_TARGET=aarch64-apple-darwin
MACOS_MINIMUM_VERSION=11.0
MACOS_SDK=MacOSX26.1.sdk
MACOS_SDK_URL=https://github.com/joseluisq/macosx-sdks/releases/download/26.1/MacOSX26.1.sdk.tar.xz
MACOS_SDK_SHA256=beee7212d265a6d2867d0236cc069314b38d5fb3486a6515734e76fa210c784c
MACOS_SDK_DIR=.tmp/macos-sdk

main() {
  CI=true pnpm --dir src/frontend install --frozen-lockfile
  CI=true pnpm --dir src/desktop install --frozen-lockfile

  # linuxdeploy ships as an AppImage, and Docker has no FUSE to mount it.
  APPIMAGE_EXTRACT_AND_RUN=1 pnpm --dir src/desktop tauri build --ci -- --locked
  cargo test --release --locked --manifest-path src/desktop/Cargo.toml

  # Reuse the web bundle built by Tauri for Linux.
  download_macos_sdk
  SDKROOT="$PWD/$MACOS_SDK_DIR/$MACOS_SDK" MACOSX_DEPLOYMENT_TARGET=$MACOS_MINIMUM_VERSION \
    cargo zigbuild --release --locked --manifest-path src/desktop/Cargo.toml \
    --target "$MACOS_TARGET" --features tauri/custom-protocol

  package_macos_app
}

##########################################################
# Supporting functions
##########################################################
download_macos_sdk() {
  if [ -d "$MACOS_SDK_DIR/$MACOS_SDK" ]; then
    return
  fi

  mkdir -p "$MACOS_SDK_DIR"
  staging=$(mktemp -d "$MACOS_SDK_DIR/download.XXXXXXXX")
  trap 'rm -rf "$staging"' EXIT

  curl -fsSL -o "$staging/sdk.tar.xz" "$MACOS_SDK_URL"
  echo "$MACOS_SDK_SHA256  $staging/sdk.tar.xz" | sha256sum --check --quiet
  tar xJf "$staging/sdk.tar.xz" -C "$staging"
  mv "$staging/$MACOS_SDK" "$MACOS_SDK_DIR/"
}

# Tauri's macOS bundler only runs on macOS.
package_macos_app() {
  name=$(jq -r .productName src/desktop/tauri.conf.json)
  identifier=$(jq -r .identifier src/desktop/tauri.conf.json)
  package=$(cargo metadata --locked --no-deps --format-version 1 --manifest-path src/desktop/Cargo.toml | jq '.packages[0]')
  binary=$(echo "$package" | jq -r .name)
  version=$(echo "$package" | jq -r .version)
  bundle=src/desktop/target/$MACOS_TARGET/release/bundle
  app=$bundle/macos/$name.app

  rm -rf "$bundle"
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$bundle/dmg"
  cp "src/desktop/target/$MACOS_TARGET/release/$binary" "$app/Contents/MacOS/"
  cp src/desktop/icons/icon.icns "$app/Contents/Resources/"

  cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>English</string>
	<key>CFBundleDisplayName</key>
	<string>$name</string>
	<key>CFBundleExecutable</key>
	<string>$binary</string>
	<key>CFBundleIconFile</key>
	<string>icon.icns</string>
	<key>CFBundleIdentifier</key>
	<string>$identifier</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleName</key>
	<string>$name</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>$version</string>
	<key>CFBundleVersion</key>
	<string>$version</string>
	<key>LSMinimumSystemVersion</key>
	<string>$MACOS_MINIMUM_VERSION</string>
	<key>NSHighResolutionCapable</key>
	<true/>
</dict>
</plist>
EOF

  rcodesign sign "$app" >/dev/null

  image=$bundle/dmg/$name.hfs
  size_mb=$(du --apparent-size -sm "$app" | cut -f1)
  truncate -s "$((size_mb + 16))M" "$image"
  mkfs.hfsplus -v "$name" "$image" >/dev/null
  hfsplus "$image" addall "$bundle/macos" >/dev/null
  hfsplus "$image" chmod 755 "/$name.app/Contents/MacOS/$binary"
  hfsplus "$image" symlink /Applications /Applications
  dmg build "$image" "$bundle/dmg/${name}_${version}_aarch64.dmg" >/dev/null
  rm "$image"

  echo "Built $bundle/dmg/${name}_${version}_aarch64.dmg"
}

##########################################################
##########################################################
main
