type Item = {kind: string; id: string; title: string; animated?: boolean};
export type ReaderFlow = {uid: string; items: {id: string; title: string}[]};

export function readerFlow(uid: string | undefined, selected: Item, ordered: readonly Item[]): ReaderFlow | undefined {
  if (!uid || !["novel", "artwork"].includes(selected.kind) || selected.animated) return;
  const seen = new Set<string>();
  const items = ordered.filter(item => {
    if (item.kind !== selected.kind || item.animated || seen.has(item.id)) return false;
    seen.add(item.id);
    return true;
  }).map(({id, title}) => ({id, title}));
  if (items.length > 1 && seen.has(selected.id)) return {uid, items};
}

export function adjacentWorks(flow: ReaderFlow | undefined, id: string) {
  const items = flow?.items ?? [];
  const index = items.findIndex(item => item.id === id);
  if (index < 0) return {};
  return {previous: items[index - 1], next: items[index + 1]};
}
