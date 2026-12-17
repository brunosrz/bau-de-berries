/** @param {import("./deployment.js").ApiDeploymentEnvironment} environment */
export function resolveSocialApiUrl({
  vercelEnvironment,
  pullRequestId,
  configuredApiUrl,
}) {
  if (vercelEnvironment === 'preview') {
    if (!pullRequestId || !/^[1-9][0-9]*$/.test(pullRequestId)) {
      throw new Error(
        'Vercel preview builds require a numeric pull request ID to select the matching API preview.',
      );
    }
    return `https://api-preview.baudeberries.com/pr-${pullRequestId}/graphql`;
  }
  if (vercelEnvironment === 'production') {
    return 'https://api.baudeberries.com/graphql';
  }
  return configuredApiUrl || 'http://localhost:8787/graphql';
}
