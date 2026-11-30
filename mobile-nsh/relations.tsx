import { t } from "nsh/i18n";
import { cleanup, signal, Text, View } from "nsh";
import { Button, Input, MenuButton } from "nsh/base";
import { PixivRelations } from "pixeval/reader";
import { type LinkTarget } from "./pixiv-links";

type Relation = Awaited<ReturnType<typeof PixivRelations.read>>;
function changes() {
  const subscribers = new Set<() => void>();
  return {
    subscribe(fn: () => void) { subscribers.add(fn); return () => { subscribers.delete(fn); }; },
    notify() { for (const fn of subscribers) fn(); },
  };
}
const bookmarks = changes();
export const onBookmarkChange = bookmarks.subscribe, bookmarksChanged = bookmarks.notify;
export const watchlist = changes();
export const workFilterChanges = changes();

export function RelationEditor(props: { uid: string; target: LinkTarget }) {
  return <RelationControls user={props.target.kind === "user"}
    read={() => PixivRelations.read(props.uid, props.target)}
    write={value => PixivRelations.update(props.uid, props.target, value)} />;
}

export function RelationControls(props: { user: boolean; read: () => Promise<Relation>; write: (value: Relation) => Promise<void> }) {
  const user = props.user;
  const open = signal(false), busy = signal(false), confirmed = signal<Relation | null>(null);
  const privateMode = signal(false), tags = signal(""), error = signal("");
  let active = true;
  cleanup(() => { active = false; });
  function show(value: Relation) {
    confirmed.set(value); privateMode.set(value.private); tags.set(value.tags.join("\n"));
  }
  function relationStatus() {
    const value = confirmed();
    if (!value?.active) return user ? t("relations.NoFollow") : t("relations.NoBookmark");
    if (value.private) return user ? t("relations.PrivateFollow") : t("relations.PrivateBookmark");
    return user ? t("relations.PublicFollow") : t("relations.PublicBookmark");
  }
  async function read() {
    if (busy()) return;
    open.set(true); busy.set(true); error.set("");
    try { const value = await props.read(); if (active) show(value); }
    catch (e) { if (active) error.set(String(e)); }
    finally { if (active) busy.set(false); }
  }
  async function save(keep: boolean) {
    if (busy() || !confirmed()) return;
    const list = [...new Set(tags().split(/\r?\n/).map(tag => tag.trim()).filter(Boolean))];
    busy.set(true); error.set("");
    try {
      await props.write({ active: keep, private: privateMode(), tags: list });
      if (!active) return;
      const next = await props.read();
      if (active) show(next);
    } catch (e) {
      if (!active) return;
      // A transport failure can occur after Pixiv has applied the write.
      // Reconcile with a read; never automatically send the write again.
      try {
        const next = await props.read();
        if (active) { show(next); error.set(t("relations.Reconciled", { error: String(e) })); }
      } catch {
        if (active) { confirmed.set(null); error.set(t("relations.Unconfirmed")); }
      }
    } finally {
      // The detail view may have closed after Pixiv applied the write but before its reply arrived.
      if (!user) bookmarksChanged();
      if (active) busy.set(false);
    }
  }
  return <View class="gap-2">
    <If when={!open()}><Button class="min-h-11 justify-center" onPress={read}><Text>{user ? t("relations.ManageFollow") : t("relations.ManageBookmark")}</Text></Button></If>
    <If when={open()}>
      <If when={busy()}><Text>{t("relations.Syncing")}</Text></If>
      <If when={error()}><Text>{error()}</Text></If>
      <If when={!busy() && !confirmed()}><Button class="min-h-11 justify-center" onPress={read}><Text>{user ? t("relations.ReloadFollow") : t("relations.ReloadBookmark")}</Text></Button></If>
      <If when={confirmed()}>
        <Text>{relationStatus()}</Text>
        <MenuButton class="min-h-11 justify-center" accessibilityLabel={user ? t("discovery.FollowingVisibility") : t("discovery.BookmarkVisibility")} disabled={busy()}
          items={[{ id:"public", label:t("home.Public"), checked:!privateMode() }, { id:"private", label:t("home.Private"), checked:privateMode() }]}
          onSelect={({id}) => privateMode.set(id === "private")}><Text>{privateMode() ? t("home.Private") : t("home.Public")}</Text></MenuButton>
        <If when={!user}><Input multiline class="min-h-11" value={tags()} accessibilityLabel={t("home.BookmarkTag")}
          placeholder={t("relations.TagLines")} onChange={({value}) => tags.set(value)} /></If>
        <Button class="min-h-11 justify-center" disabled={busy()} onPress={() => save(true)}><Text>{user ? t("relations.SaveFollow") : t("relations.SaveBookmark")}</Text></Button>
        <If when={confirmed()!.active}><Button class="min-h-11 justify-center" disabled={busy()} onPress={() => save(false)}><Text>{user ? t("relations.RemoveFollow") : t("relations.RemoveBookmark")}</Text></Button></If>
      </If>
    </If>
  </View>;
}
