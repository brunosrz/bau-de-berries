#!/usr/bin/env bash
set -euo pipefail
target="$1"
tmp="$RUNNER_TEMP"

gradle_release() {
  local project="$1" attempt log="$tmp/gradle-release.log"
  for attempt in 1 2 3; do
    if "$project/gradlew" --no-daemon --max-workers=2 "-Dorg.gradle.jvmargs=-Xmx5g -XX:MaxMetaspaceSize=1g" --project-dir "$project" :app:assembleRelease :app:bundleRelease > "$log" 2>&1; then
      cat "$log"
      return 0
    fi
    cat "$log"
    if ! grep -qE '429|Too Many Requests' "$log" || [[ "$attempt" == 3 ]]; then return 1; fi
    sleep "$((attempt * 30))"
  done
}

case "$target" in
  web)
    pnpm --filter @baudeberries/web build:release
    pnpm --filter @baudeberries/store build:release
    pnpm --filter @baudeberries/social build
    tar -czf "$tmp/site.tar.gz" -C apps/web/.output-release .
    tar -czf "$tmp/loja.tar.gz" -C apps/loja/.output-release .
    tar -czf "$tmp/social.tar.gz" -C apps/social/dist .
    node utils/package-release.mjs "$target" "$tmp/site.tar.gz" "$tmp/loja.tar.gz" "$tmp/social.tar.gz"
    ;;
  android-site|android-loja)
    app=mobile
    if [[ "$target" == android-loja ]]; then app=loja-mobile; fi
    pnpm --filter "@baudeberries/$app" capacitor:build
    gradle_release "apps/$app/android"
    node utils/package-release.mjs "$target" \
      "apps/$app/android/app/build/outputs/apk/release/app-release-unsigned.apk" \
      "apps/$app/android/app/build/outputs/bundle/release/app-release.aab"
    ;;
  android-social)
    pnpm --filter @baudeberries/social i18n:compile
    pnpm --filter @baudeberries/social exec expo prebuild --platform android --no-install
    node utils/release-android-unsigned.mjs apps/social/android/app/build.gradle
    gradle_release apps/social/android
    node utils/package-release.mjs "$target" \
      apps/social/android/app/build/outputs/apk/release/app-release-unsigned.apk \
      apps/social/android/app/build/outputs/bundle/release/app-release.aab
    ;;
  ios-site|ios-loja|ios-social)
    derived="$tmp/$target-derived"
    if [[ "$target" == ios-social ]]; then
      pnpm --filter @baudeberries/social i18n:compile
      pnpm --filter @baudeberries/social exec expo prebuild --platform ios --no-install
      (cd apps/social/ios && pod install)
      workspace="$(find apps/social/ios -maxdepth 1 -name '*.xcworkspace' -print -quit)"
      [[ -n "$workspace" ]]
      scheme="$(basename "$workspace" .xcworkspace)"
      xcodebuild -workspace "$workspace" -scheme "$scheme" -sdk iphoneos -configuration Release \
        -derivedDataPath "$derived" CODE_SIGNING_ALLOWED=NO build
    else
      app=mobile
      if [[ "$target" == ios-loja ]]; then app=loja-mobile; fi
      pnpm --filter "@baudeberries/$app" capacitor:build
      xcodebuild -project "apps/$app/ios/App/App.xcodeproj" -scheme App -sdk iphoneos -configuration Release \
        -derivedDataPath "$derived" CODE_SIGNING_ALLOWED=NO build
    fi
    app_path="$(find "$derived/Build/Products/Release-iphoneos" -maxdepth 1 -name '*.app' -print -quit)"
    [[ -n "$app_path" ]]
    mkdir -p "$tmp/$target/Payload"
    ditto "$app_path" "$tmp/$target/Payload/$(basename "$app_path")"
    (cd "$tmp/$target" && ditto -c -k --sequesterRsrc --keepParent Payload "$tmp/$target.ipa")
    node utils/package-release.mjs "$target" "$tmp/$target.ipa"
    ;;
  desktop-linux|desktop-windows|desktop-macos)
    platform=linux
    extension=AppImage
    if [[ "$target" == desktop-windows ]]; then platform=win; extension=exe; fi
    if [[ "$target" == desktop-macos ]]; then platform=mac; extension=dmg; fi
    pnpm --filter @baudeberries/desktop exec electron-builder "--$platform" --publish never
    shopt -s nullglob
    count=0
    for file in apps/desktop/release/*."$extension"; do count=$((count + 1)); package="$file"; done
    if [[ "$count" != 1 ]]; then echo "Pacote desktop ausente ou ambíguo" >&2; exit 1; fi
    node utils/package-release.mjs "$target" "$package"
    ;;
  *) echo "Alvo desconhecido: $target" >&2; exit 1 ;;
esac
