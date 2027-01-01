#!/bin/bash
set -e
cd "$(dirname "$0")"
arch=()
[ "$1" = pack ] && arch=(--arch arm64 --arch x86_64)
swift build -c release "${arch[@]}"
tool=$(swift build -c release "${arch[@]}" --show-bin-path)/Kavra
app=build/Kavra.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$tool" "$app/Contents/MacOS/Kavra"
cp Kavra.icns ../windows/ui/{city.html,city.css,city.js,base.css} "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>Kavra</string>
    <key>CFBundleIconFile</key><string>Kavra</string>
    <key>CFBundleIdentifier</key><string>com.ramazan.kavra</string>
    <key>CFBundleName</key><string>Kavra</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.42.1</string>
    <key>CFBundleVersion</key><string>63</string>
    <key>LSMinimumSystemVersion</key><string>14.0</string>
    <key>LSUIElement</key><true/>
    <key>NSAppTransportSecurity</key><dict><key>NSAllowsLocalNetworking</key><true/></dict>
    <key>NSHighResolutionCapable</key><true/>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>NSCameraUsageDescription</key><string>Two uses, both only when you turn them on: reading your lips while a question or a panel is open, and one photo when you press Selfie or Photo of the screen on your phone. The lips are read on this Mac and nothing of it is kept. A photo goes only to your own Telegram chat. Without this the rest of Kavra works as before.</string>
    <key>NSMicrophoneUsageDescription</key><string>Kavra listens only while you hold the right Option key and whisper. The sound becomes text and is not kept. Without this the rest of Kavra works as before.</string>
    <key>NSSpeechRecognitionUsageDescription</key><string>Kavra turns what you whisper, or say in a voice message from your phone, into text. This Mac does it if it can. For some languages the sound goes to Apple. Kavra does not keep it.</string>
    <key>NSAppleEventsUsageDescription</key><string>Kavra asks this app only for what you want at that moment: which song is playing, which file you have selected, the address of a page that you carry to your other computer, or to export a document you dropped. It changes nothing else there.</string>
    <key>NSLocalNetworkUsageDescription</key><string>Kavra looks for your other computer in this network, so that one mouse and one keyboard work on both. Only if you connect them under Two computers. Without this the rest of Kavra works as before.</string>
    <key>NSDesktopFolderUsageDescription</key><string>Kavra opens this folder only for a project you work on there: it copies the project before a job from your phone, so that you can undo it, and converts files that you choose. The copies stay on this Mac.</string>
    <key>NSDocumentsFolderUsageDescription</key><string>Kavra opens this folder only for a project you work on there: it copies the project before a job from your phone, so that you can undo it, and converts files that you choose. The copies stay on this Mac.</string>
    <key>NSDownloadsFolderUsageDescription</key><string>Kavra opens this folder only for a project you work on there: it copies the project before a job from your phone, so that you can undo it, and converts files that you choose. The copies stay on this Mac.</string>
</dict>
</plist>
PLIST
# The reasons that macOS shows when it asks for a permission, in the language of the Mac.
mkdir -p "$app/Contents/Resources/en.lproj" "$app/Contents/Resources/tr.lproj"
cp words/en.strings "$app/Contents/Resources/en.lproj/InfoPlist.strings"
cp words/tr.strings "$app/Contents/Resources/tr.lproj/InfoPlist.strings"
plutil -lint "$app/Contents/Info.plist" "$app/Contents/Resources/"*.lproj/InfoPlist.strings
if [ "$1" = pack ]; then
    codesign --force --sign - "$app"
    codesign --verify --strict "$app"
    desk=$(mktemp -d)
    mv "$app" "$desk/"
    ln -s /Applications "$desk/Applications"
    for try in 1 2 3; do
        hdiutil create -volname Kavra -srcfolder "$desk" -format UDZO -ov build/Kavra-mac.dmg && break
        [ "$try" = 3 ] && exit 1
        sleep 5
    done
    exit 0
fi
identity=$(security find-identity -p codesigning | awk '/"Kavra Local"/ {print $2; exit}')
[ -n "$identity" ] || identity=$(security find-identity -v -p codesigning | awk 'NR==1 && $2 ~ /^[0-9A-F]+$/ {print $2}')
old=adhoc
codesign -d -r- /Applications/Kavra.app 2>/dev/null | grep -q "certificate leaf" && old=steady
if [ -n "$identity" ] && codesign --force --sign "$identity" "$app"; then new=steady; else new=adhoc; codesign --force --sign - "$app"; fi
if [ "$old" = adhoc ] || [ "$new" = adhoc ]; then
    tccutil reset Accessibility com.ramazan.kavra >/dev/null 2>&1 || true
    tccutil reset ScreenCapture com.ramazan.kavra >/dev/null 2>&1 || true
fi
echo "Signed: $new."
pkill -x Kavra || true
for _ in $(seq 25); do pgrep -x Kavra >/dev/null || break; sleep 0.2; done
place=/Applications
[ -w "$place" ] || { place=~/Applications; mkdir -p "$place"; }
rm -rf ~/Applications/Kavra.app "$place/Kavra.app"
mv "$app" "$place/"
sleep 0.5
extra=()
if [ -d build/check ]; then
    "$tool" --check "$PWD/build/check"
    extra=(--args --live "$PWD/build/check")
fi
open "$place/Kavra.app" "${extra[@]}" || { sleep 2; open "$place/Kavra.app" "${extra[@]}"; }
echo "Kavra is running. It is installed in $place."
