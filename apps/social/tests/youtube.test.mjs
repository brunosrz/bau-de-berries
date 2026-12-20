import test from 'node:test';
import assert from 'node:assert/strict';
import { youtubeVideoId } from '../src/lib/social-youtube.ts';

test('reconhece links públicos de vídeos e transmissões', () => {
  const id = 'MB6wjOV0EDI';
  for (const url of [
    'https://www.youtube.com/live/' + id + '?si=test',
    'https://www.youtube.com/watch?v=' + id,
    'https://youtu.be/' + id,
    'https://m.youtube.com/shorts/' + id,
  ])
    assert.equal(youtubeVideoId(url), id);
});
test('rejeita domínios falsos e identificadores inválidos', () => {
  for (const url of [
    'https://youtube.com.evil.test/watch?v=MB6wjOV0EDI',
    'javascript:alert(1)',
    'https://youtube.com/watch?v=abc',
  ]) {
    assert.equal(youtubeVideoId(url), null);
  }
});
