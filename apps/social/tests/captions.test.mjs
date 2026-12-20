import assert from 'node:assert/strict';
import test from 'node:test';
import { parseSocialCaptions } from '../src/lib/social-captions.ts';

test('interpreta horários, identificadores e texto WebVTT', () => {
  const cues = parseSocialCaptions(
    'WEBVTT\r\n\r\n1\r\n00:01.250 --> 00:03.500 align:start\r\n<b>Olá</b>\r\nmundo\r\n\r\n00:00:04.000 --> 00:00:05.000\r\nFim',
  );
  assert.deepEqual(cues, [
    { start: 1.25, end: 3.5, text: 'Olá\nmundo' },
    { start: 4, end: 5, text: 'Fim' },
  ]);
});

test('ignora intervalos inválidos e blocos sem texto', () => {
  assert.deepEqual(
    parseSocialCaptions(
      'WEBVTT\n\n00:03.000 --> 00:01.000\nInválido\n\n00:04.000 --> 00:05.000',
    ),
    [],
  );
});
