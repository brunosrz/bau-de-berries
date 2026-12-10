import assert from 'node:assert/strict';
import test from 'node:test';
import { getYouTubeEmbedUrl, getYouTubeVideoId } from '../src/lib/youtube.ts';

const videoId = 'dQw4w9WgXcQ';
const embedUrl = `https://www.youtube-nocookie.com/embed/${videoId}`;

test('recognizes standard, short, shorts, live, and privacy-enhanced URLs', () => {
  for (const url of [
    `https://www.youtube.com/watch?v=${videoId}&list=PL123`,
    `https://youtu.be/${videoId}?t=30`,
    `https://youtube.com/shorts/${videoId}`,
    `https://m.youtube.com/live/${videoId}`,
    `https://music.youtube.com/v/${videoId}`,
    `https://www.youtube.com/embed/${videoId}`,
    `https://www.youtube-nocookie.com/embed/${videoId}`,
  ]) {
    assert.equal(getYouTubeVideoId(url), videoId);
    assert.equal(getYouTubeEmbedUrl(url), embedUrl);
  }
});

test('rejects malformed IDs, unsupported paths, and lookalike hosts', () => {
  for (const url of [
    'https://youtu.be/short',
    'https://youtu.be/dQw4w9WgXcQ/extra',
    `https://www.youtube.com/watch?v=${videoId}&v=anothervideo1`,
    `https://www.youtube.com/embed/${videoId}/extra`,
    `https://youtube.com.evil.example/watch?v=${videoId}`,
    `https://youtu.be/${videoId}.evil`,
  ]) {
    assert.equal(getYouTubeEmbedUrl(url), null, url);
  }
});

test('rejects non-HTTPS links, credentials, ports, and invalid input', () => {
  for (const url of [
    `http://youtu.be/${videoId}`,
    `https://attacker@youtu.be/${videoId}`,
    `https://youtu.be:8443/${videoId}`,
    'not a URL',
    undefined,
  ]) {
    assert.equal(getYouTubeEmbedUrl(url), null);
  }
});
