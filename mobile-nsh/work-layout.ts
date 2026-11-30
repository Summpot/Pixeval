export const layouts = { grid: "grid.Grid", waterfall: "grid.Waterfall" } as const;
export const densities = { compact: { label: "grid.Compact", minimum: 112 }, normal: { label: "grid.Normal", minimum: 155 }, large: { label: "grid.Large", minimum: 210 } } as const;
export const orderings = { feed: "grid.Feed", popularity: "grid.Popularity", newest: "grid.Newest", oldest: "grid.Oldest" } as const;

interface SortableWork { bookmarks: number; published: string }

export function sortLoaded<T extends SortableWork>(items: T[], order: keyof typeof orderings) {
  if (order === "feed") return items;
  if (order === "popularity") return [...items].sort((a, b) => b.bookmarks - a.bookmarks);
  const dated = items.map(item => ({ item, time: Date.parse(item.published) }));
  dated.sort((a, b) => {
    if (!Number.isFinite(a.time)) return Number.isFinite(b.time) ? 1 : 0;
    if (!Number.isFinite(b.time)) return -1;
    return order === "newest" ? b.time - a.time : a.time - b.time;
  });
  return dated.map(entry => entry.item);
}
