import { t } from "nsh/i18n";
import { cleanup, signal, Text, View } from "nsh";
import { PixivRelations } from "pixeval/reader";
import type { LinkTarget } from "./pixiv-links";
import { AppButton, IconButton } from "./ui/button";
import { Chip } from "./ui/chip";
import { ErrorBanner, NoticeBar, SegmentedControl } from "./ui/controls";
import { TextField } from "./ui/input";
import { BottomSheet } from "./ui/sheet";

type Relation = Awaited<ReturnType<typeof PixivRelations.read>>;
function changes<T = void>() {
  const subscribers = new Set<(value: T) => void>();
  return {
    subscribe(fn: (value: T) => void) { subscribers.add(fn); return () => { subscribers.delete(fn); }; },
    notify(value: T) { for (const fn of subscribers) fn(value); },
  };
}
const bookmarks = changes();
export const onBookmarkChange = bookmarks.subscribe, bookmarksChanged = bookmarks.notify;
const confirmedBookmarks = changes<{ uid: string; target: LinkTarget; active: boolean }>();
export const onWorkBookmarkRead = confirmedBookmarks.subscribe;
export const watchlist = changes();
export const workFilterChanges = changes();

export function RelationEditor(props: { uid: string; target: LinkTarget; initialActive?: boolean | null; compact?: boolean }) {
  return <Each of={[{uid: props.uid, target: props.target}]} key={item => item.uid + "/" + item.target.kind + "/" + item.target.id}>
    {item => <RelationControls user={item().target.kind === "user"} compact={props.compact} initialActive={props.initialActive}
      read={() => PixivRelations.read(item().uid, item().target)}
      onConfirmed={value => {
        if (item().target.kind !== "user") confirmedBookmarks.notify({...item(), active: value.active});
      }}
      write={value => PixivRelations.update(item().uid, item().target, value)} />}
  </Each>;
}

export function RelationControls(props: {
  user: boolean;
  compact?: boolean;
  initialActive?: boolean | null;
  onConfirmed?: (value: Relation) => void;
  read: () => Promise<Relation>;
  write: (value: Relation) => Promise<void>;
}) {
  const open = signal(false), busy = signal<"read" | "write" | null>(null);
  const confirmed = signal<Relation | null>(null), error = signal("");
  const privateMode = signal(false), labels = signal<string[]>([]), input = signal("");
  const title = () => props.user ? t("relations.ManageFollow") : t("relations.ManageBookmark");
  const trigger = () => props.user ? "relation-follow" : "relation-bookmark";
  const selected = () => confirmed()?.active ?? props.initialActive ?? false;
  let generation = 0, live = true;
  cleanup(() => { live = false; ++generation; });

  function show(value: Relation) {
    confirmed.set(value);
    privateMode.set(value.private);
    labels.set([...value.tags]);
    input.set("");
    props.onConfirmed?.(value);
  }
  function status() {
    if (!confirmed()?.active) return props.user ? t("relations.NoFollow") : t("relations.NoBookmark");
    if (confirmed()!.private) return props.user ? t("relations.PrivateFollow") : t("relations.PrivateBookmark");
    return props.user ? t("relations.PublicFollow") : t("relations.PublicBookmark");
  }
  function draftTags() {
    return [...new Set([...labels(), ...input().split(/\r?\n/).map(tag => tag.trim()).filter(Boolean)])];
  }
  function dismiss() {
    open.set(false);
    if (busy() === "read") { ++generation; busy.set(null); }
  }
  async function read() {
    if (busy()) return;
    const version = ++generation;
    open.set(true); error.set(""); busy.set("read");
    try {
      const next = await props.read();
      if (live && generation === version) show(next);
    } catch (e) {
      if (live && generation === version) { confirmed.set(null); error.set(String(e)); }
    } finally {
      if (live && generation === version) busy.set(null);
    }
  }
  async function save(keep: boolean) {
    if (busy() || !confirmed()) return;
    const isFollow = props.user;
    busy.set("write"); error.set("");
    try {
      await props.write({ active: keep, private: privateMode(), tags: isFollow ? [] : draftTags() });
      if (!live) return;
      const next = await props.read();
      if (live) { show(next); open.set(false); }
    } catch (e) {
      if (!live) return;
      // A lost acknowledgement can follow a committed write. Never send it a second time.
      try {
        const next = await props.read();
        if (live) { show(next); error.set(t("relations.Reconciled", { error: String(e) })); }
      } catch {
        if (live) { confirmed.set(null); error.set(t("relations.Unconfirmed")); }
      }
    } finally {
      if (!isFollow) bookmarksChanged();
      if (live) busy.set(null);
    }
  }
  return <>
    <If when={props.compact} else={
      <AppButton testID={trigger()} variant={selected() ? "tonal" : "outline"} icon={props.user ? "user" : "bookmark"}
        label={title()} accessibilityState={{selected:selected()}} disabled={busy() === "write"} onPress={read} />
    }><IconButton testID={trigger()} variant={selected() ? "tonal" : "ghost"} icon={props.user ? "user" : "bookmark"}
      accessibilityLabel={title()} accessibilityState={{selected:selected()}} disabled={busy() === "write"} onPress={read} /></If>
    <BottomSheet title={title()} testID={trigger() + "-sheet"} open={open()} onOpenChange={next => { if (!next) dismiss(); }}>
      <If when={busy() === "read"}><NoticeBar message={t("relations.Syncing")} /></If>
      <If when={error()}><ErrorBanner message={error()} /></If>
      <If when={!busy() && !confirmed()}>
        <AppButton icon="refresh" onPress={read} label={props.user ? t("relations.ReloadFollow") : t("relations.ReloadBookmark")} />
      </If>
      <If when={confirmed() && busy() !== "read"}>
        <Text class="text-sm text-muted-foreground" accessibilityLiveRegion="polite">{status()}</Text>
        <SegmentedControl testID="relation-visibility" value={privateMode() ? "private" : "public"}
          accessibilityLabel={props.user ? t("discovery.FollowingVisibility") : t("discovery.BookmarkVisibility")}
          options={[{value:"public", label:t("home.Public"), disabled:!!busy()}, {value:"private", label:t("home.Private"), disabled:!!busy()}]}
          onChange={value => privateMode.set(value === "private")} />
        <If when={!props.user}>
          <View class="flex-row flex-wrap gap-2">
            <Each of={labels()} key={tag => tag}>{tag => <Chip label={tag()} disabled={!!busy()}
              removeLabel={t("relations.RemoveTag", { name: tag() })}
              onRemove={() => labels.set(labels().filter(other => other !== tag()))} />}</Each>
          </View>
          <View class="flex-row items-end gap-2">
            <TextField class="flex-1" multiline label={t("home.BookmarkTag")} value={input()} disabled={!!busy()}
              onChange={({value}) => input.set(value)} placeholder={t("relations.TagLines")} />
            <IconButton icon="plus" variant="tonal" disabled={!!busy() || !input().trim()} accessibilityLabel={t("relations.AddTag")}
              onPress={() => { labels.set(draftTags()); input.set(""); }} />
          </View>
        </If>
        <AppButton testID="relation-save" variant="primary" icon="check" loading={busy() === "write"}
          label={props.user ? t("relations.SaveFollow") : t("relations.SaveBookmark")} onPress={() => save(true)} />
        <If when={confirmed()!.active}>
          <AppButton testID="relation-remove" variant="destructive" icon="minus" disabled={!!busy()}
            label={props.user ? t("relations.RemoveFollow") : t("relations.RemoveBookmark")} onPress={() => save(false)} />
        </If>
      </If>
    </BottomSheet>
  </>;
}
