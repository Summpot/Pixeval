import { t } from "nsh/i18n";
import { cleanup, List, signal, Text, View } from "nsh";
import { Button, NavPage } from "nsh/base";
import { DiscoveryCover, PixivComments } from "pixeval/reader";
import type { LinkTarget } from "./pixiv-links";
import { CommentComposer, commentError } from "./comment-composer";
import { parts } from "./comment-media";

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
  return <NavPage title={props.route.title}><View class="flex-1 gap-2 p-3">
    <Button class="min-h-11 justify-center" onPress={() => composing.set(!composing())}><Text>{composing() ? t("comments.Hide") : thread.parent ? t("comments.WriteReply") : t("comments.WriteComment")}</Text></Button>
    <If when={composing()}><CommentComposer route={props.route} refresh={() => { if (active) void page(true); }} /></If>
    <If when={busy()}><Text>{t("comments.Loading")}</Text></If>
    <If when={error()}><Text>{error()}</Text></If>
    <If when={loaded() && !rows().length}><Text>{thread.parent ? t("comments.NoReplies") : t("comments.NoComments")}</Text></If>
    <List each={rows()} keyExtractor={row => row.id} estimatedItemSize={128} style={{flex:1}}>
      {row => <View class="gap-1 py-2">
        <Button class="min-h-11 justify-center" onPress={() => props.open({kind:"user",id:row().userId})}><Text>{row().name}</Text></Button>
        <Text>{row().date}</Text>
        <If when={row().text}><View class="flex-row flex-wrap items-center">
          <Each of={parts(row().text)}>{part => <If when={part().url} else={<Text>{part().value}</Text>}>
            <View class="h-6 w-6" accessibilityLabel={part().value}><DiscoveryCover url={part().url!} /></View>
          </If>}</Each></View></If>
        <If when={row().stamp}><View class="h-20 w-20" accessibilityLabel={t("comments.PixivStamp")}><DiscoveryCover url={row().stamp!} /></View></If>
        <Button class="min-h-11 justify-center" onPress={() => props.thread({
          uid, thread:{work:thread.work,parent:row().id}, title:t("comments.Thread", { name: row().name }),
        })}><Text>{row().replies ? t("comments.ViewReplies") : t("comments.Reply")}</Text></Button>
        <If when={row().own}><Button class="min-h-11" disabled={deleting()} onPress={() => removing.set(row().id)}><Text>{t("comments.DeleteMine")}</Text></Button></If>
      </View>}
    </List>
    <If when={removing()}><Text>{t("comments.DeletePrompt")}</Text><View class="flex-row gap-2">
      <Button class="min-h-11 flex-1" disabled={deleting()} onPress={() => removing.set("")}><Text>{t("comments.Keep")}</Text></Button>
      <Button class="min-h-11 flex-1" disabled={deleting()} onPress={remove}><Text>{t("comments.Delete")}</Text></Button></View></If>
    <View class="flex-row gap-2"><Button class="min-h-11 flex-1" disabled={busy()} onPress={() => page(true)}><Text>{t("comments.Refresh")}</Text></Button>
      <If when={next()}><Button class="min-h-11 flex-1" disabled={busy()} onPress={() => page(false)}><Text>{t("comments.More")}</Text></Button></If></View>
  </View></NavPage>;
}
