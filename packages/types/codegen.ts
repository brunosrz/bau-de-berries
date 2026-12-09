import type { CodegenConfig } from '@graphql-codegen/cli';

const config: CodegenConfig = {
  schema: '../../backend/schema.graphql',
  documents: [
    '../api-client/src/graphql/backend-capabilities.graphql',
    '../api-client/src/graphql/backend-modules.graphql',
    '../api-client/src/graphql/echo.graphql',
  ],
  generates: {
    'src/graphql/generated.ts': {
      plugins: ['typescript', 'typescript-operations'],
      config: { enumsAsTypes: true },
    },
  },
};

export default config;
