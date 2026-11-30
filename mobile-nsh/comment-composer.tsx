import { t } from "nsh/i18n";
import { cleanup, List, signal, Text, View } from "nsh";
import { Button, Input } from "nsh/base";
import { DiscoveryCover, PixivComments } from "pixeval/reader";
import { emoji, stamps } from "./comment-media";
import type { CommentRoute } from "./comments";

const commentErrors = [
  "comments.InvalidId", "comments.NoThread", "comments.NextPage",
  "account.AuthExpired", "comments.Forbidden", "comments.Rejected",
  "comments.ContentError", "comments.DeleteUnconfirmed", "comments.ReadStatus",
  "comments.SaveStatus", "comments.Unchecked", "comments.LockStatus",
  "comments.StillSending", "comments.ClearStatus", "comments.ReadDraft",
  "comments.ClearDraft", "comments.SaveDraft",
] as const;
export function commentError(error: unknown) {
  const message = error instanceof Error ? error.message : String(error).replace(/^Error: /, "");
  const rate = /^account\.RateLimited:(\d+)$/.exec(message);
  if (rate) return t("account.RateLimited", { seconds: rate[1] });
  const key = commentErrors.find(item => item === message);
  return key ? t(key) : message;
}

// Serialise writes across page instances, including a quick Back and re-open.
const pending = new Map<string,Promise<void>>();
export function CommentComposer(props: {route: CommentRoute; refresh: () => void}) {
  const {uid, thread} = props.route;
  const key = [uid, thread.work.kind, thread.work.id, thread.parent ?? "0"].join(":");
  return <CommentEditor draftKey={key} refresh={props.refresh}
    read={() => PixivComments.draft(uid,thread)} pending={() => PixivComments.pending(uid,thread)}
    save={value => PixivComments.saveDraft(uid,thread,value)}
    send={(value, stamp) => PixivComments.send(uid,thread,value,stamp)}
    acknowledge={() => PixivComments.acknowledge(uid,thread)} />;
}

export function CommentEditor(props: {
  draftKey: string; refresh: () => void; read: () => Promise<string>; pending: () => Promise<boolean>;
  save: (value: string) => Promise<void>; send: (text: string, stamp: number | null) => Promise<unknown>;
  acknowledge: () => Promise<void>;
}) {
  const key = props.draftKey;
  const text = signal(""), ready = signal(false), busy = signal(false), status = signal("");
  const picker = signal(""), stamp = signal<number | null>(null), uncertain = signal(false);
  let active = true, revision = 0;
  cleanup(() => { active = false; });
  function save(value: string) {
    const version = ++revision;
    const task = (pending.get(key) ?? Promise.resolve()).catch(() => {}).then(() => {
      if (version === revision) return props.save(value);
    });
    pending.set(key, task);
    task.catch(e => { if (active && version === revision) status.set(t("comments.DraftError", { error: commentError(e) })); })
      .finally(() => { if (pending.get(key) === task) pending.delete(key); });
    return task;
  }
  function edit(value: string) { text.set(value); void save(value); }
  async function load() {
    try {
      await pending.get(key);
      const [draft, unresolved] = await Promise.all([props.read(),props.pending()]);
      if (active) { text.set(draft); ready.set(true); uncertain.set(unresolved); status.set(unresolved ? t("comments.CheckPrevious") : ""); }
    } catch (e) { if (active) status.set(commentError(e)); }
  }
  async function submit() {
    if (!ready() || busy() || uncertain()) return;
    busy.set(true); status.set("");
    const selected = stamp(), sent = text(), refresh = props.refresh;
    try { await pending.get(key); }
    catch (e) { if (active) { busy.set(false); status.set(t("comments.DraftError", { error: commentError(e) })); } return; }
    try {
      await props.send(selected == null ? sent : "", selected);
    } catch (e) {
      if (active) {
        let unresolved = true;
        try { unresolved = await props.pending(); } catch { /* Keep editing locked if the journal is unavailable. */ }
        if (active) {
          uncertain.set(unresolved); busy.set(false);
          status.set(unresolved ? t("comments.CheckSend", { error: commentError(e) }) : commentError(e));
        }
      }
      return;
    } finally {
      // Closing the composer cannot determine whether Pixiv accepted an in-flight submission.
      refresh();
    }
    if (active) {
      if (selected == null) text.set("");
      busy.set(false); stamp.set(null); picker.set(""); status.set(t("comments.Sent"));
    }
  }
  async function acknowledge() {
    if (busy()) return;
    busy.set(true);
    try {
      await props.acknowledge();
      if (active) { uncertain.set(false); status.set(""); }
    } catch (e) { if (active) status.set(commentError(e)); }
    finally { if (active) busy.set(false); }
  }
  void load();
  const count = () => Array.from(text()).length;
  return <View class="gap-1">
    <If when={ready()}><If when={!busy() && !uncertain()} else={<Text>{text()}</Text>}>
      <Input multiline value={text()} accessibilityLabel={t("comments.Draft")} placeholder={t("comments.Enter")} onChange={({value}) => edit(value)} />
    </If>
      <View class="flex-row gap-1"><Text>{`${count()}/140`}</Text>
        <Button class="min-h-11 flex-1" disabled={busy() || uncertain()} onPress={() => picker.set(picker() === "emoji" ? "" : "emoji")}><Text>{t("comments.Emoji")}</Text></Button>
        <Button class="min-h-11 flex-1" disabled={busy() || uncertain()} onPress={() => picker.set(picker() === "stamp" ? "" : "stamp")}><Text>{t("comments.Stickers")}</Text></Button></View>
      <If when={picker() === "emoji"}><List horizontal each={emoji} keyExtractor={e => e.token} estimatedItemSize={64} style={{height:62}}>
        {e => <Button class="w-16 items-center" accessibilityLabel={e().label} disabled={busy() || uncertain()} onPress={() => {
          stamp.set(null); edit(text()+e().token); picker.set("");
        }}><View class="w-9 h-9"><DiscoveryCover url={e().url} /></View><Text>{e().label}</Text></Button>}
      </List></If>
      <If when={picker() === "stamp"}><List horizontal each={stamps} keyExtractor={s => String(s.id)} estimatedItemSize={64} style={{height:64}}>
        {s => <Button class="w-16 items-center" accessibilityLabel={t("comments.Stamp", { id: s().id })} disabled={busy() || uncertain()} onPress={() => { stamp.set(s().id); picker.set(""); }}>
          <View class="h-14 w-14"><DiscoveryCover url={s().url} /></View></Button>}
      </List></If>
      <If when={stamp() != null}><Button class="min-h-11" disabled={busy() || uncertain()} onPress={() => stamp.set(null)}><Text>{t("comments.ClearStamp", { id: stamp()! })}</Text></Button></If>
      <If when={!uncertain()}><Button class="min-h-11 justify-center" disabled={busy() || (stamp() == null && (!text().trim() || count()>140))} onPress={submit}>
        <Text>{busy() ? t("comments.Sending") : stamp() == null ? t("comments.Send") : t("comments.SendStamp")}</Text></Button></If>
      <If when={uncertain()}><Button class="min-h-11" disabled={busy()} onPress={acknowledge}><Text>{t("comments.Resume")}</Text></Button></If>
    </If>
    <If when={status()}><Text>{status()}</Text></If>
    <If when={!ready() && status()}><Button class="min-h-11" onPress={load}><Text>{t("comments.ReloadDraft")}</Text></Button></If>
  </View>;
}
