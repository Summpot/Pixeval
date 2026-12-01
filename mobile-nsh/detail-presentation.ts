import type { LinkDetail, LinkTarget } from "pixeval/reader";

export function detailPresentation(target: LinkTarget, item: LinkDetail) {
  const work = target.kind === "artwork" || target.kind === "novel";
  const authorLink = item.links.find(link => link.target.kind === "user");
  const authorId = target.kind === "user" ? target.id : item.authorId || authorLink?.target.id;
  const hasMetadata = work
    ? item.createDate || (item.width && item.height) || item.textLength != null || item.totalView != null || item.totalBookmarks != null
    : item.handle || item.region || item.stats?.length;
  return {
    authorId,
    avatarName: target.kind.endsWith("-series") ? item.authorName || item.title : item.title,
    // The old user DTO supplied only `about`, displayed as plain Text. Current user
    // records always carry followed and a sanitized caption, which can be empty.
    description: item.caption ?? (item.followed == null ? item.about : undefined),
    summary: hasMetadata ? undefined : item.summary,
    links: item.links.filter(link => !work || !item.authorName || link.target.kind !== "user"),
  };
}
