import { t } from "nsh/i18n";
import { cleanup, Keyboard, signal, Text, View, windowSize } from "nsh";
import { DiscoveryCover, PixivComments } from "pixeval/reader";
import { emoji, stamps } from "./comment-media";
import type { CommentRoute } from "./comments";
import { AppButton, IconButton } from "./ui/button";
import { TextField } from "./ui/input";
import { BottomSheet } from "./ui/sheet";
import { Card } from "./ui/surface";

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
  const picker = signal<"emoji" | "stamp" | "">(""), stamp = signal<number | null>(null), uncertain = signal(false);
  const count = () => Array.from(text()).length;
  const editable = () => ready() && !busy() && !uncertain();
  const canSend = () => editable() && (stamp() != null || (text().trim().length > 0 && count() <= 140));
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
    if (!canSend()) return;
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
  function openPicker(kind: "emoji" | "stamp") {
    Keyboard.dismiss();
    picker.set(kind);
  }
  function chooseEmoji(token: string) {
    if (!editable()) return;
    stamp.set(null); edit(text() + token); picker.set("");
  }
  function chooseStamp(id: number) {
    if (!editable()) return;
    stamp.set(id); picker.set("");
  }
  void load();
  return <Card class="gap-1 p-2">
    <If when={ready()}>
      <If when={editable()} else={<Text class="text-card-foreground">{text()}</Text>}>
        <TextField testID="comment-draft" multiline style={{maxHeight:112}} value={text()} accessibilityLabel={t("comments.Draft")}
          placeholder={t("comments.Enter")} onChange={({value}) => edit(value)} />
      </If>
      <View class="flex-row flex-wrap items-center gap-1">
        <IconButton testID="comment-emoji" icon="heart" accessibilityLabel={t("comments.Emoji")} disabled={!editable()} onPress={() => openPicker("emoji")} />
        <IconButton testID="comment-stickers" icon="image" accessibilityLabel={t("comments.Stickers")} disabled={!editable()} onPress={() => openPicker("stamp")} />
        <Text testID="comment-count" class={"flex-1 text-sm " + (count() > 140 ? "text-destructive" : "text-muted-foreground")}>{`${count()}/140`}</Text>
        <If when={!uncertain()}><AppButton testID="comment-send" variant="primary" size="sm" icon="arrow-up" disabled={!canSend()} loading={busy()}
          label={busy() ? t("comments.Sending") : stamp() == null ? t("comments.Send") : t("comments.SendStamp")} onPress={submit} /></If>
      </View>
      <If when={stamp() != null}><AppButton size="sm" icon="close" label={t("comments.ClearStamp", {id:stamp()!})} disabled={!editable()} onPress={() => stamp.set(null)} /></If>
      <If when={uncertain()}><AppButton icon="check" label={t("comments.Resume")} loading={busy()} onPress={acknowledge} /></If>
    </If>
    <If when={status()}><Text class="text-sm text-card-foreground" accessibilityLiveRegion="polite">{status()}</Text></If>
    <If when={!ready() && status()}><AppButton icon="refresh" label={t("comments.ReloadDraft")} onPress={load} /></If>
    <BottomSheet title={picker() === "emoji" ? t("comments.Emoji") : t("comments.Stickers")}
      open={!!picker()} onOpenChange={open => { if (!open) picker.set(""); }}>
      <View testID="comment-media-grid" class="flex-row flex-wrap">
        <If when={picker() === "emoji"}><Each of={emoji} key={e => e.token}>{e =>
          <MediaTile testID={"comment-emoji-" + e().label} caption={e().label} label={e().label} url={e().url} onPress={() => chooseEmoji(e().token)} />
        }</Each></If>
        <If when={picker() === "stamp"}><Each of={stamps} key={s => s.id}>{s =>
          <MediaTile testID={"comment-stamp-" + s().id} caption={String(s().id)} label={t("comments.Stamp", {id:s().id})} url={s().url} onPress={() => chooseStamp(s().id)} />
        }</Each></If>
      </View>
    </BottomSheet>
  </Card>;
}

function MediaTile(props: {testID: string; caption: string; label: string; url: string; onPress: () => void}) {
  return <View class={windowSize().width >= 600 ? "w-1/6 p-1" : "w-1/4 p-1"}>
    <AppButton testID={props.testID} variant="secondary" size="sm" class="px-1" accessibilityLabel={props.label} onPress={props.onPress}>
      <View class="w-full items-center gap-1" style={{pointerEvents:"none"}}>
        <View class="h-9 w-9"><DiscoveryCover url={props.url} quiet /></View>
        <Text class="text-center text-sm text-secondary-foreground">{props.caption}</Text>
      </View>
    </AppButton>
  </View>;
}
