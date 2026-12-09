import type { CodegenConfig } from '@graphql-codegen/cli';

const config: CodegenConfig = {
  schema: '../../backend/schema.graphql',
  documents: '../../packages/api-client/src/graphql/**/*.graphql',
  generates: {
    'src/graphql/generated.ts': {
      plugins: ['typescript', 'typescript-operations'],
      config: { enumsAsTypes: true },
    },
  },
};

export default config;
