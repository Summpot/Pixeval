type Item = {kind: string; id: string; title: string};
export type NovelFlow = {uid: string; items: {id: string; title: string}[]};

export function novelFlow(uid: string | undefined, selected: Item, ordered: readonly Item[]): NovelFlow | undefined {
  if (!uid || selected.kind !== "novel") return;
  const seen = new Set<string>();
  const items = ordered.filter(item => {
    if (item.kind !== "novel" || seen.has(item.id)) return false;
    seen.add(item.id);
    return true;
  }).map(({id, title}) => ({id, title}));
  if (items.length > 1 && seen.has(selected.id)) return {uid, items};
}

export function adjacentNovels(flow: NovelFlow | undefined, id: string) {
  const items = flow?.items ?? [];
  const index = items.findIndex(item => item.id === id);
  if (index < 0) return {};
  return {previous: items[index - 1], next: items[index + 1]};
}
