export type GraphQLResult<TData> = {
  data?: TData;
  errors?: Array<{ message: string }>;
};

export type GraphQLRequest<TVariables extends object> = {
  query: string;
  variables?: TVariables;
};

const endpoint =
  import.meta.env.VITE_API_URL ?? 'http://localhost:8787/graphql';

export async function requestGraphQL<
  TData,
  TVariables extends object = Record<string, never>,
>({ query, variables }: GraphQLRequest<TVariables>): Promise<TData> {
  const response = await fetch(endpoint, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ query, variables }),
  });

  if (!response.ok) {
    throw new Error(`GraphQL request failed with status ${response.status}`);
  }

  const result = (await response.json()) as GraphQLResult<TData>;
  if (result.errors?.length || !result.data) {
    throw new Error(
      result.errors?.[0]?.message ?? 'GraphQL response has no data',
    );
  }

  return result.data;
}
