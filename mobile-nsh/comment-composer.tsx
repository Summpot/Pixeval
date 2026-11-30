import { cleanup, List, signal, Text, View } from "nsh";
import { Button, Input } from "nsh/base";
import { DiscoveryCover, PixivComments } from "pixeval/reader";
import { emoji, stamps } from "./comment-media";
import type { CommentRoute } from "./comments";

// Serialise writes across page instances, including a quick Back and re-open.
const pending = new Map<string,Promise<void>>();
export function CommentComposer(props: {route: CommentRoute; posted: () => void}) {
  const {uid, thread} = props.route;
  const key = [uid, thread.work.kind, thread.work.id, thread.parent ?? "0"].join(":");
  const text = signal(""), ready = signal(false), busy = signal(false), status = signal("");
  const picker = signal(""), stamp = signal<number | null>(null), uncertain = signal(false);
  let active = true, revision = 0;
  cleanup(() => { active = false; });
  function save(value: string) {
    const version = ++revision;
    const task = (pending.get(key) ?? Promise.resolve()).catch(() => {}).then(() => {
      if (version === revision) return PixivComments.saveDraft(uid,thread,value);
    });
    pending.set(key, task);
    task.catch(e => { if (active && version === revision) status.set("草稿保存失败 · "+String(e)); })
      .finally(() => { if (pending.get(key) === task) pending.delete(key); });
    return task;
  }
  function edit(value: string) { text.set(value); void save(value); }
  async function load() {
    try {
      await pending.get(key);
      const [draft, unresolved] = await Promise.all([PixivComments.draft(uid,thread),PixivComments.pending(uid,thread)]);
      if (active) { text.set(draft); ready.set(true); uncertain.set(unresolved); status.set(unresolved ? "上次发送尚未确认，请刷新并核对评论" : ""); }
    } catch (e) { if (active) status.set(String(e)); }
  }
  async function submit() {
    if (!ready() || busy() || uncertain()) return;
    busy.set(true); status.set("");
    const selected = stamp(), sent = text();
    try { await pending.get(key); }
    catch (e) { if (active) { busy.set(false); status.set("草稿保存失败 · "+String(e)); } return; }
    try {
      await PixivComments.send(uid, thread, selected == null ? sent : "", selected);
    } catch (e) {
      if (active) {
        let unresolved = true;
        try { unresolved = await PixivComments.pending(uid, thread); } catch { /* Keep editing locked if the journal is unavailable. */ }
        if (active) {
          uncertain.set(unresolved); busy.set(false);
          status.set(unresolved ? "尚未确认发送，请刷新并核对评论 · "+String(e) : String(e));
        }
      }
      return;
    }
    if (active) {
      if (selected == null) text.set("");
      busy.set(false); stamp.set(null); picker.set(""); status.set("已发送");
    }
    props.posted();
  }
  async function acknowledge() {
    if (busy()) return;
    busy.set(true);
    try {
      await PixivComments.acknowledge(uid,thread);
      if (active) { uncertain.set(false); status.set(""); }
    } catch (e) { if (active) status.set(String(e)); }
    finally { if (active) busy.set(false); }
  }
  void load();
  const count = () => Array.from(text()).length;
  return <View class="gap-1">
    <If when={ready()}><If when={!busy() && !uncertain()} else={<Text>{text()}</Text>}>
      <Input multiline value={text()} accessibilityLabel="评论草稿" placeholder="输入评论" onChange={({value}) => edit(value)} />
    </If>
      <View class="flex-row gap-1"><Text>{`${count()}/140`}</Text>
        <Button class="min-h-11 flex-1" disabled={busy() || uncertain()} onPress={() => picker.set(picker() === "emoji" ? "" : "emoji")}><Text>表情</Text></Button>
        <Button class="min-h-11 flex-1" disabled={busy() || uncertain()} onPress={() => picker.set(picker() === "stamp" ? "" : "stamp")}><Text>贴纸</Text></Button></View>
      <If when={picker() === "emoji"}><List horizontal each={emoji} keyExtractor={e => e.token} estimatedItemSize={64} style={{height:62}}>
        {e => <Button class="w-16 items-center" accessibilityLabel={e().label} disabled={busy() || uncertain()} onPress={() => {
          stamp.set(null); edit(text()+e().token); picker.set("");
        }}><View class="w-9 h-9"><DiscoveryCover url={e().url} /></View><Text>{e().label}</Text></Button>}
      </List></If>
      <If when={picker() === "stamp"}><List horizontal each={stamps} keyExtractor={s => String(s.id)} estimatedItemSize={64} style={{height:64}}>
        {s => <Button class="w-16 items-center" accessibilityLabel={`贴纸 ${s().id}`} disabled={busy() || uncertain()} onPress={() => { stamp.set(s().id); picker.set(""); }}>
          <View class="h-14 w-14"><DiscoveryCover url={s().url} /></View></Button>}
      </List></If>
      <If when={stamp() != null}><Button class="min-h-11" disabled={busy() || uncertain()} onPress={() => stamp.set(null)}><Text>{`取消所选贴纸 ${stamp()}`}</Text></Button></If>
      <If when={!uncertain()}><Button class="min-h-11 justify-center" disabled={busy() || (stamp() == null && (!text().trim() || count()>140))} onPress={submit}>
        <Text>{busy() ? "正在发送…" : stamp() == null ? "发送评论" : "发送所选贴纸"}</Text></Button></If>
      <If when={uncertain()}><Button class="min-h-11" disabled={busy()} onPress={acknowledge}><Text>已核对，返回编辑</Text></Button></If>
    </If>
    <If when={status()}><Text>{status()}</Text></If>
    <If when={!ready() && status()}><Button class="min-h-11" onPress={load}><Text>重新读取草稿</Text></Button></If>
  </View>;
}
