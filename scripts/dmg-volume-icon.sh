#!/usr/bin/env bash
#
# Swap the dmg's volume icon with a custom icon.
#
# Tauri has no config key for this.
# DmgConfig in tauri-utils only covers the background,
# the window size and the two icon positions, and the bundler always passes the app icon
# as create-dmg's --volicon.
# The icon is used after the dmg is built and changing it requires a rebuild.
#
# Requires hdiutil and SetFile. This should come with macOS and the GitHub macOS runners
# This should only run on macOS and skip other operating systems.
set -euo pipefail

VOLUME_ICON="${1:-icons/MDL-DMG-Icon-Default.icns}"

if [[ "$(uname -s)" != "Darwin" ]]; then
	echo "the dmg volume icon is a macOS thing, skipping"
	exit 0
fi

if [[ ! -f "$VOLUME_ICON" ]]; then
	echo "no volume icon at $VOLUME_ICON"
	exit 1
fi

if ! command -v SetFile > /dev/null; then
	echo "SetFile is missing, it ships with the Xcode command line tools"
	exit 1
fi

# rw.* files are create-dmg's copies and are skipped
DMGS="$(find src-tauri/target -maxdepth 5 -path '*/release/bundle/dmg/*.dmg' -not -name 'rw.*' 2>/dev/null | sort || true)"

if [[ -z "$DMGS" ]]; then
	echo "no dmg under src-tauri/target, run the tauri build first"
	exit 1
fi

while IFS= read -r DMG; do
	[[ -n "$DMG" ]] || continue
	echo "setting the volume icon on $(basename "$DMG")"

	WORK="$(mktemp -d)"

	# a finished dmg is compressed, so it has to be opened before anything inside can change
	hdiutil convert "$DMG" -format UDRW -o "$WORK/rw" > /dev/null

	MOUNT="$(hdiutil attach -nobrowse "$WORK/rw.dmg" | grep -o '/Volumes/.*' | head -1)"
	if [[ -z "$MOUNT" ]]; then
		echo "could not mount the working image for $(basename "$DMG")"
		rm -rf "$WORK"
		exit 1
	fi

	cp "$VOLUME_ICON" "$MOUNT/.VolumeIcon.icns"
	# the file on its own is not enough so the volume also needs the custom icon flag set
	SetFile -a C "$MOUNT"

	hdiutil detach "$MOUNT" > /dev/null
	hdiutil convert "$WORK/rw.dmg" -format UDZO -ov -o "${DMG%.dmg}" > /dev/null

	rm -rf "$WORK"
	echo "  done"
done <<< "$DMGS"
