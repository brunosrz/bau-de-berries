import assert from 'node:assert/strict';
import test from 'node:test';
import { previewResourcesFor } from './preview-resources.mjs';

test('shares preview storage and rate limiting while isolating each PR Worker', () => {
  const first = previewResourcesFor('36');
  const second = previewResourcesFor('42');

  assert.equal(first.databaseName, 'bau-de-berries-preview');
  assert.equal(first.bucketName, 'bau-de-berries-preview');
  assert.equal(first.rateLimitNamespaceId, '2001');
  assert.equal(first.databaseName, second.databaseName);
  assert.equal(first.bucketName, second.bucketName);
  assert.equal(first.rateLimitNamespaceId, second.rateLimitNamespaceId);
  assert.notEqual(first.workerName, second.workerName);
  assert.equal(first.workerName, 'bau-de-berries-api-pr-36');
  assert.equal(first.previewPrefix, '/pr-36');
});

test('rejects invalid pull request identifiers before building resource names', () => {
  for (const pullRequestId of ['', '0', '036', '36.5', '../36']) {
    assert.throws(() => previewResourcesFor(pullRequestId), {
      message:
        'A positive numeric pull request ID is required for preview resources.',
    });
  }
});
