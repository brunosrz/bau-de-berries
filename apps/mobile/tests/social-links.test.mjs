import assert from 'node:assert/strict';
import test from 'node:test';
import {
  getMobileAuthCode,
  getMobileYouTubeEmbed,
} from '../src/social-links.ts';

test('converts supported YouTube URLs to privacy-enhanced embeds', () => {
  const videoId = 'MB6wjOV0EDI';
  const expected = `https://www.youtube-nocookie.com/embed/${videoId}`;
  assert.equal(
    getMobileYouTubeEmbed(`https://www.youtube.com/watch?v=${videoId}`),
    expected,
  );
  assert.equal(
    getMobileYouTubeEmbed(`https://youtube.com/live/${videoId}?feature=share`),
    expected,
  );
  assert.equal(getMobileYouTubeEmbed(`https://youtu.be/${videoId}`), expected);
});

test('rejects malformed and lookalike video URLs', () => {
  assert.equal(
    getMobileYouTubeEmbed('https://youtube.com/watch?v=short'),
    null,
  );
  assert.equal(
    getMobileYouTubeEmbed('https://youtube.com.evil.test/watch?v=MB6wjOV0EDI'),
    null,
  );
  assert.equal(getMobileYouTubeEmbed('javascript:alert(1)'), null);
  assert.equal(getMobileYouTubeEmbed(undefined), null);
});

test('accepts only the app OAuth callback and a correctly sized opaque code', () => {
  const code = 'a'.repeat(64);
  assert.equal(
    getMobileAuthCode(`baudeberries://auth/callback?code=${code}`),
    code,
  );
  assert.equal(
    getMobileAuthCode(`baudeberries://auth/callback?code=${'a'.repeat(20)}`),
    null,
  );
  assert.equal(getMobileAuthCode(`https://auth/callback?code=${code}`), null);
  assert.equal(
    getMobileAuthCode(`baudeberries://other/callback?code=${code}`),
    null,
  );
});
