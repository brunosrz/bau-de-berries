// Mantém a ordem da conversa e limita cada grupo de respostas separadamente.
export function selectSocialThread<T extends {depth: number}>(
  thread: T[],
  options: {above: boolean; below: number; branching: number},
) {
  const included = new Set<number>()
  const counts = new Map<number, number>()
  return thread.filter(item => {
    if (item.depth < 0) return options.above
    if (item.depth === 0) {
      included.add(0)
      return true
    }
    for (const depth of [...included]) if (depth >= item.depth) included.delete(depth)
    for (const depth of [...counts.keys()]) if (depth > item.depth) counts.delete(depth)
    if (!included.has(item.depth - 1) || item.depth > options.below) return false
    const count = counts.get(item.depth) ?? 0
    counts.set(item.depth, count + 1)
    if (count >= options.branching) return false
    included.add(item.depth)
    return true
  })
}
