/** Seleciona uma operação nomeada e os fragmentos transitivamente utilizados. */
export function selectGraphqlOperation(
  documents: string,
  name: string,
): string {
  const definitions = documents
    .split(/(?=^(?:query|mutation|fragment)\s)/m)
    .map((definition) => definition.trim())
    .filter(Boolean);
  const operations = new Map<string, string>();
  const fragments = new Map<string, string>();
  for (const definition of definitions) {
    const match = /^(query|mutation|fragment)\s+(\w+)/.exec(definition);
    if (!match) continue;
    (match[1] === 'fragment' ? fragments : operations).set(
      match[2],
      definition,
    );
  }
  const operation = operations.get(name);
  if (!operation) throw new Error('Operação GraphQL desconhecida: ' + name);
  const selected = [operation];
  const visited = new Set<string>();
  for (let index = 0; index < selected.length; index++) {
    for (const match of selected[index].matchAll(/\.\.\.(\w+)/g)) {
      const fragmentName = match[1];
      if (visited.has(fragmentName)) continue;
      const fragment = fragments.get(fragmentName);
      if (!fragment)
        throw new Error('Fragmento GraphQL desconhecido: ' + fragmentName);
      visited.add(fragmentName);
      selected.push(fragment);
    }
  }
  return selected.join('\n');
}
