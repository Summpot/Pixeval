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

export function RelationEditor(props: { uid: string; target: LinkTarget }) {
  const user = props.target.kind === "user", noun = user ? "关注" : "收藏";
  const open = signal(false), busy = signal(false), confirmed = signal<Relation | null>(null);
  const privateMode = signal(false), tags = signal(""), error = signal("");
  let active = true;
  cleanup(() => { active = false; });
  function show(value: Relation) {
    confirmed.set(value); privateMode.set(value.private); tags.set(value.tags.join("\n"));
  }
  async function read() {
    if (busy()) return;
    open.set(true); busy.set(true); error.set("");
    try { const value = await PixivRelations.read(props.uid, props.target); if (active) show(value); }
    catch (e) { if (active) error.set(String(e)); }
    finally { if (active) busy.set(false); }
  }
  async function save(keep: boolean) {
    if (busy() || !confirmed()) return;
    const list = [...new Set(tags().split(/\r?\n/).map(tag => tag.trim()).filter(Boolean))];
    busy.set(true); error.set("");
    try {
      await PixivRelations.update(props.uid, props.target, { active: keep, private: privateMode(), tags: list });
      if (!user) bookmarksChanged();
      const next = await PixivRelations.read(props.uid, props.target);
      if (active) show(next);
    } catch (e) {
      if (!active) return;
      // A transport failure can occur after Pixiv has applied the write.
      // Reconcile with a read; never automatically send the write again.
      try {
        const next = await PixivRelations.read(props.uid, props.target);
        if (active) { show(next); error.set("已重新读取当前状态 · " + String(e)); }
        if (!user) bookmarksChanged();
      } catch {
        if (active) { confirmed.set(null); error.set("尚未确认更改，请重新读取状态"); }
      }
    } finally { if (active) busy.set(false); }
  }
  return <View class="gap-2">
    <If when={!open()}><Button class="min-h-11 justify-center" onPress={read}><Text>{"管理" + noun}</Text></Button></If>
    <If when={open()}>
      <If when={busy()}><Text>正在与 Pixiv 同步…</Text></If>
      <If when={error()}><Text>{error()}</Text></If>
      <If when={!busy() && !confirmed()}><Button class="min-h-11 justify-center" onPress={read}><Text>{"重新读取" + noun + "状态"}</Text></Button></If>
      <If when={confirmed()}>
        <Text>{confirmed()!.active ? (confirmed()!.private ? "已私密" : "已公开") + noun : "尚未" + noun}</Text>
        <MenuButton class="min-h-11 justify-center" accessibilityLabel={noun + "可见性"} disabled={busy()}
          items={[{ id:"public", label:"公开", checked:!privateMode() }, { id:"private", label:"私密", checked:privateMode() }]}
          onSelect={({id}) => privateMode.set(id === "private")}><Text>{privateMode() ? "私密" : "公开"}</Text></MenuButton>
        <If when={!user}><Input multiline class="min-h-11" value={tags()} accessibilityLabel="收藏标签"
          placeholder="收藏标签，每行一个" onChange={({value}) => tags.set(value)} /></If>
        <Button class="min-h-11 justify-center" disabled={busy()} onPress={() => save(true)}><Text>{"保存" + noun}</Text></Button>
        <If when={confirmed()!.active}><Button class="min-h-11 justify-center" disabled={busy()} onPress={() => save(false)}><Text>{"取消" + noun}</Text></Button></If>
      </If>
    </If>
  </View>;
}
