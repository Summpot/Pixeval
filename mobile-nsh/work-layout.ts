export const layouts = { grid: "网格", waterfall: "瀑布流" };
export const densities = { compact: { label: "紧凑", minimum: 112 }, normal: { label: "标准", minimum: 155 }, large: { label: "宽松", minimum: 210 } };
export const orderings = { feed: "来源顺序", popularity: "收藏数降序", newest: "最新发布", oldest: "最早发布" };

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
