const sharedDatabaseName = 'bau-de-berries-preview';
const sharedBucketName = 'bau-de-berries-preview';
const sharedRateLimitNamespaceId = '2001';

export function previewResourcesFor(pullRequestId) {
  if (!/^[1-9][0-9]*$/.test(pullRequestId ?? '')) {
    throw new Error(
      'A positive numeric pull request ID is required for preview resources.',
    );
  }

  return {
    databaseName: sharedDatabaseName,
    bucketName: sharedBucketName,
    rateLimitNamespaceId: sharedRateLimitNamespaceId,
    workerName: `bau-de-berries-api-pr-${pullRequestId}`,
    previewPrefix: `/pr-${pullRequestId}`,
  };
}
