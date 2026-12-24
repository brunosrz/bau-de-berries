import { createHash } from 'node:crypto';
import { createReadStream } from 'node:fs';

export const releaseAssets = Object.freeze({
  web: [
    'baudeberries-web.tar.gz',
    'baudeberries-loja-web.tar.gz',
    'baudeberries-social-web.tar.gz',
  ],
  'android-site': [
    'baudeberries-site-android-unsigned.apk',
    'baudeberries-site-android-unsigned.aab',
  ],
  'android-loja': [
    'baudeberries-loja-android-unsigned.apk',
    'baudeberries-loja-android-unsigned.aab',
  ],
  'android-social': [
    'baudeberries-social-android-unsigned.apk',
    'baudeberries-social-android-unsigned.aab',
  ],
  'ios-site': ['baudeberries-site-ios-unsigned.ipa'],
  'ios-loja': ['baudeberries-loja-ios-unsigned.ipa'],
  'ios-social': ['baudeberries-social-ios-unsigned.ipa'],
  'desktop-linux': ['baudeberries-desktop-linux.AppImage'],
  'desktop-windows': ['baudeberries-desktop-windows.exe'],
  'desktop-macos': ['baudeberries-desktop-macos.dmg'],
});

export async function sha256(path) {
  const hash = createHash('sha256');
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest('hex');
}
