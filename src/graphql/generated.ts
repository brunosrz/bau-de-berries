export type Maybe<T> = T | null;
export type InputMaybe<T> = Maybe<T>;
/** All built-in and custom scalars, mapped to their actual values */
export type Scalars = {
  ID: { input: string; output: string };
  String: { input: string; output: string };
  Boolean: { input: boolean; output: boolean };
  Int: { input: number; output: number };
  Float: { input: number; output: number };
};

export type BackendCapabilities = {
  __typename?: 'BackendCapabilities';
  api: Scalars['String']['output'];
  objectStorage: Scalars['String']['output'];
  persistence: Scalars['String']['output'];
};

export type BackendModule = {
  __typename?: 'BackendModule';
  name: Scalars['String']['output'];
  state: Scalars['String']['output'];
};

export type BackendModulesPage = {
  __typename?: 'BackendModulesPage';
  nodes: Array<BackendModule>;
  pageInfo: PageInfo;
};

export type MutationRoot = {
  __typename?: 'MutationRoot';
  echo: Scalars['String']['output'];
};

export type MutationRootEchoArgs = {
  value: Scalars['String']['input'];
};

export type PageInfo = {
  __typename?: 'PageInfo';
  endCursor?: Maybe<Scalars['String']['output']>;
  hasNextPage: Scalars['Boolean']['output'];
};

export type QueryRoot = {
  __typename?: 'QueryRoot';
  backendCapabilities: BackendCapabilities;
  backendModules: BackendModulesPage;
  foundationStatus: Scalars['String']['output'];
};

export type QueryRootBackendModulesArgs = {
  after?: InputMaybe<Scalars['String']['input']>;
  first?: InputMaybe<Scalars['Int']['input']>;
};

/** Internal type. DO NOT USE DIRECTLY. */
type Exact<T extends { [key: string]: unknown }> = { [K in keyof T]: T[K] };
/** Internal type. DO NOT USE DIRECTLY. */
export type Incremental<T> =
  | T
  | {
      [P in keyof T]?: P extends ' $fragmentName' | '__typename' ? T[P] : never;
    };
export type BackendCapabilitiesQueryVariables = Exact<{ [key: string]: never }>;

export type BackendCapabilitiesQuery = {
  backendCapabilities: {
    api: string;
    persistence: string;
    objectStorage: string;
  };
};

export type BackendModulesQueryVariables = Exact<{
  first?: number | null | undefined;
  after?: string | null | undefined;
}>;

export type BackendModulesQuery = {
  backendModules: {
    nodes: Array<{ name: string; state: string }>;
    pageInfo: { hasNextPage: boolean; endCursor: string | null };
  };
};

export type EchoMutationVariables = Exact<{
  value: string;
}>;

export type EchoMutation = { echo: string };
