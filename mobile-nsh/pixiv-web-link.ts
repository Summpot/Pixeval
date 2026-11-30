import type { LinkTarget } from "./pixiv-links";

export function webLink(target: LinkTarget, author?: string) {
  const base = "https://www.pixiv.net/";
  if (!/^[1-9]\d*$/.test(target.id)) return "";
  switch (target.kind) {
    case "artwork": return base + "artworks/" + target.id;
    case "novel": return base + "novel/show.php?id=" + target.id;
    case "user": return base + "users/" + target.id;
    case "novel-series": return base + "novel/series/" + target.id;
    case "manga-series": return author && /^[1-9]\d*$/.test(author) ? base + "user/" + author + "/series/" + target.id : "";
    default: return "";
  }
}
