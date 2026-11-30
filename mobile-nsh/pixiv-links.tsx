import { t } from "nsh/i18n";
import { cleanup, Clipboard, Scroll, signal, Text, View, type ViewRef } from "nsh";
import { Button, Input, NavPage } from "nsh/base";
import { Share } from "nsh-extra";
import { BlockedUsers, MobileAccounts, OnlineArt, OnlineNovel, PixivCollections, PixivLinks, WorkActivity } from "pixeval/reader";
import { type Accounts } from "./accounts";
import { RelationEditor, watchlist } from "./relations";
import { DownloadPages } from "./download-pages";
import { Biography, CollectionLinks, type Collection } from "./collections";
import { webLink } from "./pixiv-web-link";
import { DetailBlockMenu } from "./work-filter";

export type LinkTarget = Awaited<ReturnType<typeof PixivLinks.parse>>;
type Detail = Awaited<ReturnType<typeof PixivLinks.detail>>;
const kindNames: Record<string, Parameters<typeof t>[0]> = {
  artwork: "search.Artwork", novel: "search.Novel", user: "search.User", "manga-series": "links.MangaSeries", "novel-series": "links.NovelSeries",
};
function message(error: unknown) { return error instanceof Error ? error.message : String(error); }

export function LinkInput(props: { initial?: string; open: (target: LinkTarget) => void }) {
  const input = signal(props.initial ?? "");
  const error = signal(props.initial !== undefined ? t("links.Invalid") : "");
  const busy = signal(false);
  let active = true;
  cleanup(() => { active = false; });
  async function open() {
    if (busy() || !input().trim()) return;
    busy.set(true); error.set("");
    try {
      const target = await PixivLinks.parse(input().trim());
      if (active) props.open(target);
    } catch (failure) { if (active) error.set(message(failure)); }
    finally { if (active) busy.set(false); }
  }
  return <NavPage title={t("shell.OpenLink")}>
    <Scroll class="flex-1" contentClass="gap-3 p-4" keyboardShouldPersistTaps="handled">
      <Input testID="pixiv-link" value={input()} onChange={({ value }) => input.set(value)} autoCapitalize="none" autoCorrect={false}
        accessibilityLabel={t("links.Link")} placeholder={t("links.Paste")} />
      <Button class="min-h-11 justify-center" disabled={busy() || !input().trim()} onPress={open}><Text>{t("links.Open")}</Text></Button>
      <If when={error()}><Text>{error()}</Text></If>
    </Scroll>
  </NavPage>;
}

export function LinkedItem(props: {
  target: LinkTarget; open: (target: LinkTarget) => void; login: (changed: (next: Accounts) => void) => void;
  search: (kind: string, tag: string) => void;
  collection: (list: Collection) => void;
  comments: (uid: string, work: LinkTarget) => void;
  readNovel: (book: NonNullable<Awaited<ReturnType<typeof OnlineNovel.open>>>, uid: string, offline: boolean) => void;
  readArt: (book: NonNullable<Awaited<ReturnType<typeof OnlineArt.open>>>, uid: string) => void;
}) {
  const detail = signal<Detail | null>(null);
  const busy = signal(false);
  const guest = signal(false);
  const error = signal("");
  const uid = signal(""), saved = signal<boolean | null>(null), changing = signal(false), feedback = signal("");
  const queueing = signal(false);
  const updatingWatch = signal(false);
  const opening = signal(false);
  const shareable = signal(false), sharing = signal(false);
  let shareAnchor: ViewRef | undefined;
  const author = () => (props.target.kind === "user" ? props.target : detail()?.links.find(link => link.target.kind === "user")?.target)?.id;
  const url = () => webLink(props.target, author());
  let active = true, sequence = 0;
  void Share.available().then(value => { if (active) shareable.set(value); }).catch(() => {});
  cleanup(() => { active = false; if (opening()) { if (props.target.kind === "novel") OnlineNovel.cancel(); else OnlineArt.cancel(); } });
  async function load(account?: Accounts) {
    const current = ++sequence;
    busy.set(true); error.set(""); detail.set(null); guest.set(false);
    uid.set(""); saved.set(null); feedback.set(""); changing.set(false);
    const live = () => active && current === sequence;
    try {
      const accounts = account ?? await MobileAccounts.list();
      if (!live()) return;
      if (!accounts.activeUid) { guest.set(true); return; }
      uid.set(accounts.activeUid);
      const result = await PixivLinks.detail(accounts.activeUid, props.target);
      if (!live()) return;
      detail.set(result);
      if (result.storageError) feedback.set(result.storageError);
      if (["artwork", "novel"].includes(props.target.kind)) {
        const keep = await WorkActivity.isSaved(accounts.activeUid, props.target);
        if (live()) saved.set(keep);
      }
    } catch (failure) { if (live()) error.set(message(failure)); }
    finally { if (live()) busy.set(false); }
  }
  async function copyId() {
    try {
      const result = await Clipboard.writeText(props.target.id);
      if (active) feedback.set(result === "written" ? t("links.Copied") : result === "requested" ? t("links.Requested") : t("search.CopyFailed"));
    } catch (e) { if (active) feedback.set(message(e)); }
  }
  async function shareLink(copy: boolean) {
    const link = url();
    if (!link || sharing()) return;
    sharing.set(true); feedback.set("");
    try {
      if (copy) {
        const state = await Clipboard.writeText(link);
        if (active) feedback.set(state === "written" ? t("links.CopiedLink") :
          state === "requested" ? t("search.CopyRequested") : t("search.CopyFailed"));
      } else await Share.show({ url: link, anchor: shareAnchor });
    } catch (error) { if (active) feedback.set(message(error)); }
    finally { if (active) sharing.set(false); }
  }
  async function readNovel(offline: boolean) {
    if (!uid() || opening()) return;
    const version = sequence;
    opening.set(true); feedback.set("");
    try {
      const book = await OnlineNovel.open(uid(), props.target.id, offline);
      if (active && sequence === version && book) props.readNovel(book, uid(), offline);
    } catch (e) { if (active && sequence === version) feedback.set(message(e)); }
    finally { if (active) opening.set(false); }
  }
  async function readArt() {
    if (!uid() || opening()) return;
    const version = sequence;
    opening.set(true); feedback.set("");
    try {
      const book = await OnlineArt.open(uid(),props.target.id);
      if (active && sequence === version && book) props.readArt(book, uid());
    } catch (e) { if (active && sequence === version) feedback.set(message(e)); }
    finally { if (active) opening.set(false); }
  }
  async function download() {
    if (!uid() || queueing()) return;
    const version = sequence;
    queueing.set(true); feedback.set("");
    try {
      const added = await WorkActivity.download(uid(), props.target);
      if (active && version === sequence) feedback.set(added ? t("links.Queued") : t("links.AlreadyQueued"));
    } catch (e) { if (active && version === sequence) feedback.set(message(e)); }
    finally { if (active) queueing.set(false); }
  }
  async function toggleLater() {
    if (!uid() || saved() === null || changing()) return;
    const keep = !saved(), revision = sequence;
    changing.set(true); feedback.set("");
    try {
      await WorkActivity.setSaved(uid(), props.target, keep);
      if (active && revision === sequence) saved.set(keep);
    } catch (e) { if (active && revision === sequence) feedback.set(message(e)); }
    finally { if (active && revision === sequence) changing.set(false); }
  }
  async function setWatch() {
    const current = detail()?.watched;
    if (current == null || !uid() || updatingWatch()) return;
    const version = sequence, account = uid();
    updatingWatch.set(true); feedback.set("");
    let warning = "";
    try { await PixivCollections.watch(account, props.target, !current); }
    catch (e) { warning = message(e); }
    watchlist.notify();
    if (!active || version !== sequence) return;
    // Read again even if the change timed out. A retry must start from confirmed data.
    await load();
    if (active) { updatingWatch.set(false); if (warning) feedback.set(warning); }
  }
  void load();
  return <NavPage title={t(kindNames[props.target.kind])}>
    <Scroll class="flex-1" contentClass="gap-3 p-4" keyboardShouldPersistTaps="handled">
      <Text>{`ID · ${props.target.id}`}</Text>
      <Button class="min-h-11 justify-center" onPress={copyId}><Text>{t("links.CopyId")}</Text></Button>
      <If when={url()}><View ref={shareAnchor} class="flex-row gap-2">
        <Button class="min-h-11 flex-1 justify-center" disabled={sharing()} onPress={() => shareLink(true)}><Text>{t("links.CopyLink")}</Text></Button>
        <If when={shareable()}><Button class="min-h-11 flex-1 justify-center" disabled={sharing()} onPress={() => shareLink(false)}><Text>{t("links.ShareLink")}</Text></Button></If>
      </View></If>
      <If when={feedback()}><Text>{feedback()}</Text></If>
      <If when={busy()}><Text>{t("links.Loading")}</Text></If>
      <If when={guest()}><Button class="min-h-11 justify-center" onPress={() => props.login((next) => { void load(next); })}>
        <Text>{t("links.SignIn")}</Text></Button></If>
      <If when={error()}><Text>{error()}</Text>
        <Button class="min-h-11 justify-center" disabled={busy()} onPress={() => load()}><Text>{t("shell.Retry")}</Text></Button></If>
      <If when={props.target.kind === "novel" && uid()}>
        <Button class="min-h-11 justify-center" disabled={opening()} onPress={() => readNovel(false)}><Text>{t("links.ReadNovel")}</Text></Button>
        <Button class="min-h-11 justify-center" disabled={opening()} onPress={() => readNovel(true)}><Text>{t("links.ReadCached")}</Text></Button>
        <If when={opening()}><Text>{t("links.OpeningNovel")}</Text></If>
      </If>
      <If when={detail()}>
        <Text class="text-xl font-semibold">{detail()!.title}</Text>
        <If when={props.target.kind === "artwork"}><Button class="min-h-11 justify-center" disabled={opening()} onPress={readArt}>
          <Text>{opening()?t("links.OpeningWork"):t("links.ViewWork")}</Text></Button></If>
        <Text>{detail()!.summary}</Text>
        <If when={detail()!.about}><Biography text={detail()!.about!} /></If>
        <CollectionLinks uid={uid()} target={props.target} open={props.collection} />
        <DetailBlockMenu author={author()}
          tags={detail()!.tags} block={(author, value) => BlockedUsers.fromDetail(uid(), author, value)} />
        <If when={detail()!.watched != null}><Button class="min-h-11 justify-center" disabled={updatingWatch()} onPress={setWatch}>
          <Text>{detail()!.watched ? t("links.Unwatch") : t("links.Watch")}</Text></Button></If>
        <If when={props.target.kind === "artwork" || props.target.kind === "novel"}>
          <Button class="min-h-11 justify-center" onPress={() => props.comments(uid(),props.target)}><Text>{t("links.Comments")}</Text></Button>
          <Button class="min-h-11 justify-center" disabled={queueing()} onPress={download}><Text>{t("links.Download")}</Text></Button>
          <If when={detail()!.downloadPages}><DownloadPages uid={uid()} target={props.target} count={detail()!.downloadPages!} /></If>
        </If>
        <If when={uid() && (["artwork", "novel"].includes(props.target.kind) || (props.target.kind === "user" && props.target.id !== uid()))}>
          <RelationEditor uid={uid()} target={props.target} />
        </If>
        <If when={saved() !== null}><Button class="min-h-11 justify-center" disabled={changing()} onPress={toggleLater}>
          <Text>{saved() ? t("links.RemoveLater") : t("links.AddLater")}</Text></Button></If>
        <Each of={detail()!.tags}>{tag => <Button class="min-h-11 justify-center" onPress={() => props.search(props.target.kind, tag())}>
          <Text>{"#" + tag()}</Text></Button>}</Each>
        <Each of={detail()!.links}>{(link) =>
          <Button class="min-h-11 justify-center" onPress={() => props.open(link().target)}><Text>{link().title}</Text></Button>}</Each>
      </If>
    </Scroll>
  </NavPage>;
}
