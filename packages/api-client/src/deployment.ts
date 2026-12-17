export type ApiDeploymentEnvironment = {
  vercelEnvironment?: string;
  pullRequestId?: string;
  configuredApiUrl?: string;
};

export { resolveSocialApiUrl } from './deployment.mjs';
