import { t } from "nsh/i18n";
import { cleanup, List, signal, Text, View } from "nsh";
import { NavPage } from "nsh/base";
import { DiscoveryCover, PixivComments } from "pixeval/reader";
import type { LinkTarget } from "./pixiv-links";
import { CommentComposer, commentError } from "./comment-composer";
import { parts } from "./comment-media";
import { ProfileAvatar } from "./profile-avatar";
import { AppButton, IconButton } from "./ui/button";
import { EmptyState, ErrorBanner, NoticeBar } from "./ui/controls";
import { BottomSheet } from "./ui/sheet";
import { Divider } from "./ui/surface";

type Thread = Parameters<typeof PixivComments.page>[1];
type Comment = Awaited<ReturnType<typeof PixivComments.page>>["items"][number];
export type CommentRoute = {uid: string; thread: Thread; title: string};

export function Comments(props: {route: CommentRoute; open: (target: LinkTarget) => void; thread: (route: CommentRoute) => void}) {
  const {uid, thread} = props.route;
  const rows = signal<Comment[]>([]), busy = signal(false), error = signal("");
  const next = signal<string | null>(null), loaded = signal(false);
  const removing = signal(""), deleting = signal(false);
  const composing = signal(false);
  let active = true;
  let refreshAfterPage = false;
  cleanup(() => { active = false; });
  async function page(refresh: boolean) {
    if (busy()) { if (refresh) refreshAfterPage = true; return; }
    if (!refresh && !next()) return;
    busy.set(true); error.set("");
    try {
      const data = await PixivComments.page(uid, thread, refresh ? null : next());
      if (!active) return;
      const prior = refresh ? [] : rows(), seen = new Set(prior.map(row => row.id));
      const fresh = data.items.filter(row => { if (seen.has(row.id)) return false; seen.add(row.id); return true; });
      rows.set([...prior, ...fresh]); next.set(data.next ?? null); loaded.set(true);
    } catch (e) { if (active) error.set(commentError(e)); }
    finally { if (active) {
      busy.set(false);
      if (refreshAfterPage) { refreshAfterPage = false; void page(true); }
    } }
  }
  async function remove() {
    const selected = removing();
    if (deleting() || !rows().some(row => row.id === selected && row.own)) return;
    deleting.set(true);
    try {
      await PixivComments.remove(uid,thread,selected);
      if (active) { rows.set(rows().filter(row => row.id !== selected)); removing.set(""); }
    } catch (e) { if (active) { removing.set(""); error.set(t("comments.CheckDelete", { error: commentError(e) })); } }
    finally { if (active) deleting.set(false); }
  }
  void page(true);
  return <NavPage title={props.route.title}><View class="flex-1 gap-2 bg-background p-3">
    <View class="flex-row items-center gap-2">
      <AppButton testID="comment-compose" class="flex-1" icon={composing() ? "close" : "edit"} variant="tonal"
        label={composing() ? t("comments.Hide") : thread.parent ? t("comments.WriteReply") : t("comments.WriteComment")}
        onPress={() => composing.set(!composing())} />
      <IconButton icon="refresh" accessibilityLabel={t("comments.Refresh")} disabled={busy()} onPress={() => page(true)} />
    </View>
    <If when={composing()}><CommentComposer route={props.route} refresh={() => { if (active) void page(true); }} /></If>
    <If when={busy()}><NoticeBar message={t("comments.Loading")} /></If>
    <If when={error()}><ErrorBanner message={error()} /></If>
    <If when={loaded() && !rows().length}><EmptyState icon="message" title={thread.parent ? t("comments.NoReplies") : t("comments.NoComments")} /></If>
    <List testID="comment-list" each={rows()} keyExtractor={row => row.id} estimatedItemSize={132} style={{flex:1}}
      keyboardShouldPersistTaps="handled">
      {row => <View testID={"comment-row-" + row().id} class="bg-card">
        <View class="flex-row items-start gap-3 px-3 pt-3 pb-1">
          <ProfileAvatar name={row().name} url={row().avatar} size={44} />
          <View class="min-w-0 flex-1 gap-1">
            <View class="flex-row flex-wrap items-center gap-x-2">
              <AppButton testID={"comment-author-" + row().id} variant="ghost" size="sm" class="px-0" label={row().name}
                onPress={() => props.open({kind:"user", id:row().userId})} />
              <If when={row().date}><Text class="text-sm text-muted-foreground">{row().date.replace(/^(\d{4}-\d{2}-\d{2})T/, "$1 ")}</Text></If>
            </View>
            <If when={row().text}><View class="flex-row flex-wrap items-center">
              <Each of={parts(row().text)}>{part => <If when={part().url} else={<Text class="max-w-full text-base text-card-foreground">{part().value}</Text>}>
                <View role="image" accessible class="h-6 w-6" accessibilityLabel={part().value}><DiscoveryCover url={part().url!} quiet /></View>
              </If>}</Each>
            </View></If>
            <If when={row().stamp}><View role="image" accessible class="h-20 w-20 rounded-lg bg-muted" accessibilityLabel={t("comments.PixivStamp")}>
              <DiscoveryCover url={row().stamp!} />
            </View></If>
            <View class="flex-row flex-wrap items-center gap-1">
              <AppButton testID={"comment-reply-" + row().id} icon="message" variant="ghost" size="sm"
                label={row().replies ? t("comments.ViewReplies") : t("comments.Reply")} onPress={() => props.thread({
                  uid, thread:{work:thread.work, parent:row().id}, title:t("comments.Thread", {name:row().name}),
                })} />
              <If when={row().own}><IconButton icon="trash" accessibilityLabel={t("comments.DeleteMine")} disabled={deleting()}
                onPress={() => removing.set(row().id)} /></If>
            </View>
          </View>
        </View>
        <Divider />
      </View>}
    </List>
    <If when={next()}><AppButton size="sm" icon="chevron-down" label={t("comments.More")} disabled={busy()} onPress={() => page(false)} /></If>
    <BottomSheet title={t("comments.DeletePrompt")} open={!!removing()} onOpenChange={open => { if (!open && !deleting()) removing.set(""); }}>
      <AppButton variant="destructive" icon="trash" label={t("comments.Delete")} loading={deleting()} onPress={remove} />
      <AppButton label={t("comments.Keep")} disabled={deleting()} onPress={() => removing.set("")} />
    </BottomSheet>
  </View></NavPage>;
}
