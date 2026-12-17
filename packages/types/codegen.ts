import type { CodegenConfig } from '@graphql-codegen/cli';

const config: CodegenConfig = {
  schema: '../../backend/schema.graphql',
  documents: [
    '../api-client/src/graphql/backend-capabilities.graphql',
    '../api-client/src/graphql/backend-modules.graphql',
    '../api-client/src/graphql/echo.graphql',
    '../api-client/src/graphql/social/*.graphql',
  ],
  generates: {
    'src/graphql/schema-types.ts': {
      plugins: ['typescript'],
      config: { enumsAsTypes: true },
    },
    'src/graphql/operations.ts': {
      plugins: ['typescript-operations'],
      config: {
        enumsAsTypes: true,
        importSchemaTypesFrom: './src/graphql/schema-types.js',
      },
    },
  },
};

export default config;
