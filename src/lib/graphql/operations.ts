import type {
  BackendCapabilitiesQuery,
  BackendModulesQuery,
  EchoMutation,
  EchoMutationVariables,
} from '../../graphql/generated.js';
import backendCapabilitiesDocument from '../../graphql/backend-capabilities.graphql?raw';
import backendModulesDocument from '../../graphql/backend-modules.graphql?raw';
import echoDocument from '../../graphql/echo.graphql?raw';
import { requestGraphQL } from './client.js';

export function getBackendCapabilities(): Promise<BackendCapabilitiesQuery> {
  return requestGraphQL({ query: backendCapabilitiesDocument });
}

export function getBackendModules(variables: {
  first: number;
  after?: string | null;
}): Promise<BackendModulesQuery> {
  return requestGraphQL({ query: backendModulesDocument, variables });
}

export function echoValue(value: string): Promise<EchoMutation> {
  return requestGraphQL({
    query: echoDocument,
    variables: { value } satisfies EchoMutationVariables,
  });
}
