import type { LinkTarget } from "./pixiv-links";

export const workKey = (item: LinkTarget) => item.kind + ":" + item.id;
export const selectable = (item: LinkTarget) => item.kind === "artwork" || item.kind === "novel";

type Relation = { active: boolean; private: boolean; tags: string[] };
type Operations = {
  download: (uid: string, item: LinkTarget) => Promise<boolean>;
  read: (uid: string, item: LinkTarget) => Promise<Relation>;
  update: (uid: string, item: LinkTarget, value: Relation) => Promise<void>;
};

export async function applySelection(uid: string, items: LinkTarget[], choice: string, tags: string,
  api: Operations, stopped: () => boolean, progress: (done: number, errors: number) => void) {
  const remaining = new Set(items.map(workKey));
  const extra = tags.split(/\r?\n/).map(tag => tag.trim()).filter(Boolean);
  let done = 0, errors = 0, firstError = "", bookmarkWriteAttempted = false;
  for (const {kind, id} of items) {
    if (stopped()) break;
    const item = {kind, id};
    try {
      if (choice === "download") await api.download(uid, item);
      else {
        const prior = await api.read(uid, item);
        if (stopped()) break;
        const desired = { active: true, private: choice === "private", tags: [...new Set([...prior.tags, ...extra])] };
        const matches = (value: Relation) => value.active && value.private === desired.private && desired.tags.every(t => value.tags.includes(t));
        if (!matches(prior)) {
          let writeError: unknown;
          bookmarkWriteAttempted = true;
          try { await api.update(uid, item, desired); } catch (e) { writeError = e; }
          // A timeout can arrive after the server committed the change.
          if (!matches(await api.read(uid, item))) throw writeError ?? Error("relations.BookmarkUnconfirmed");
        }
      }
      ++done; remaining.delete(workKey(item));
    } catch (e) {
      ++errors;
      if (!firstError) firstError = e instanceof Error ? e.message : String(e);
    }
    progress(done, errors);
  }
  return { done, errors, firstError, bookmarkWriteAttempted, remaining: [...remaining] };
}
