import { t } from "nsh/i18n";
import { cleanup, Clipboard, computed, Scroll, signal, Text, token, View, type ViewRef } from "nsh";
import { NavPage } from "nsh/base";
import { Share } from "nsh-extra";
import { BlockedUsers, DiscoveryCover, MobileAccounts, OnlineArt, OnlineNovel, PixivCollections, PixivLinks, WorkActivity } from "pixeval/reader";
import { ProfileAvatar } from "./profile-avatar";
import { detailPresentation } from "./detail-presentation";
import { type Accounts } from "./accounts";
import { RelationEditor, watchlist } from "./relations";
import { DownloadPages } from "./download-pages";
import { Biography, CollectionLinks, type Collection } from "./collections";
import { webLink } from "./pixiv-web-link";
import { DetailBlockMenu } from "./work-filter";
import { AppButton, IconButton } from "./ui/button";
import { Badge, Chip } from "./ui/chip";
import { EmptyState, ErrorBanner, NoticeBar, Skeleton } from "./ui/controls";
import { Icon } from "./ui/icon";
import { TextField } from "./ui/input";
import { BottomSheet } from "./ui/sheet";
import { Card, GroupedList, ListRow, SectionHeader } from "./ui/surface";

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
    <Scroll class="flex-1 bg-background" contentClass="p-4" keyboardShouldPersistTaps="handled">
      <Card>
        <TextField testID="pixiv-link" label={t("links.Link")} value={input()} onChange={({ value }) => input.set(value)}
          autoCapitalize="none" autoCorrect={false} placeholder={t("links.Paste")} error={error()} />
        <AppButton icon="link" label={t("links.Open")} variant="primary" loading={busy()} disabled={!input().trim()} onPress={open}/>
      </Card>
    </Scroll>
  </NavPage>;
}

function WorkMetadata(props: { detail: Detail }) {
  const values = () => {
    const item = props.detail;
    return [item.createDate?.slice(0, 10),
      item.width && item.height ? `${item.width} × ${item.height}` : null,
      item.textLength != null ? t("detailUi.Words", { count: String(item.textLength) }) : null,
      item.totalView != null ? t("detailUi.Views", { count: item.totalView }) : null,
      item.totalBookmarks != null ? t("detailUi.Bookmarks", { count: item.totalBookmarks }) : null].filter(Boolean);
  };
  return <View class="flex-row flex-wrap gap-2">
    <Each of={values()}>{value => <Text class="text-sm text-muted-foreground">{value()}</Text>}</Each>
    <If when={props.detail.isAi}><Badge label={t("detailUi.Ai")} tone="primary" /></If>
  </View>;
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
  const more = signal(false);
  const shareable = signal(false), sharing = signal(false);
  let shareAnchor: ViewRef | undefined;
  const presentation = computed(() => { const item = detail(); return item ? detailPresentation(props.target, item) : null; });
  const author = () => presentation()?.authorId ?? (props.target.kind === "user" ? props.target.id : undefined);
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
  const isWork = () => props.target.kind === "artwork" || props.target.kind === "novel";
  const readerLabel = () => props.target.kind === "novel" ? t("links.ReadNovel") : t("links.ViewWork");
  const openReader = () => props.target.kind === "novel" ? readNovel(false) : readArt();
  const pressShare = () => shareLink(false);
  const authorTarget = (): LinkTarget => ({ kind: "user", id: author()! });
  function chooseCopy(link: boolean) {
    more.set(false);
    void (link ? shareLink(true) : copyId());
  }
  void load();
  return <NavPage title={t(kindNames[props.target.kind])}>
    <View class="flex-1 bg-background">
      <View ref={shareAnchor} class="flex-row items-center gap-2 border-b border-border bg-card px-4">
        <Text testID="detail-id" class="flex-1 text-sm text-muted-foreground">{`ID · ${props.target.id}`}</Text>
        <IconButton testID="detail-more" icon="more" accessibilityLabel={t("detailUi.More")} onPress={() => more.set(true)} />
      </View>
      <Scroll testID="detail-content" class="flex-1" contentClass="gap-3 p-4" keyboardShouldPersistTaps="handled">
        <If when={busy() && !detail()}><Skeleton height={180} /></If>
        <If when={guest()}>
          <EmptyState icon="user" title={t(kindNames[props.target.kind])} action={
            <AppButton testID="detail-login" icon="user" label={t("links.SignIn")} variant="primary"
              onPress={() => props.login(next => { void load(next); })}/>
          }/>
        </If>
        <If when={error()}><ErrorBanner message={error()} action={
          <AppButton icon="refresh" label={t("shell.Retry")} disabled={busy()} onPress={() => load()} />
        }/></If>
        <If when={detail()}>
          <If when={isWork()}>
            <View testID="detail-reader" role="button" focusable accessibilityLabel={readerLabel()}
              accessibilityState={{busy: opening()}} onPress={openReader}
              class="relative min-h-11 w-full items-center justify-center overflow-hidden rounded-2xl bg-muted active:opacity-75"
              style={{ aspectRatio: Math.max(1, Math.min(2.15, detail()!.aspectRatio ?? 1.45)), maxHeight: 380 }}>
              <Icon name={props.target.kind === "novel" ? "book" : "image"} size={48} color={token("muted-foreground")} />
              <If when={detail()!.cover}>
                <View testID="detail-cover" class="absolute inset-0" style={{ pointerEvents: "none" }}>
                  <DiscoveryCover url={detail()!.cover!} detail quiet />
                </View>
              </If>
              <View class="absolute bottom-3 right-3 flex-row items-center gap-1 rounded-full px-3 py-1"
                style={{ backgroundColor: "rgba(0,0,0,0.78)", pointerEvents: "none" }}>
                <Icon name={detail()!.isUgoira ? "play" : props.target.kind === "novel" ? "book" : "expand"} size={16} color="#ffffff" />
                <Text class="text-sm font-semibold text-white">{detail()!.isUgoira ? "GIF" :
                  detail()!.pageCount ? t("detailUi.Pages", {count:String(detail()!.pageCount)}) : readerLabel()}</Text>
              </View>
            </View>
            <Text testID="detail-title" role="header" class="text-2xl font-semibold text-foreground">{detail()!.title}</Text>
            <WorkMetadata detail={detail()!} />
            <If when={presentation()!.summary}><Text class="text-sm text-muted-foreground">{presentation()!.summary}</Text></If>
            <If when={detail()!.authorName}>
              <Card>
                <View class="flex-row flex-wrap items-center gap-2">
                  <AppButton class="flex-1" variant="ghost" disabled={!author()}
                    accessibilityLabel={t("links.Author", {name: detail()!.authorName!})}
                    onPress={() => props.open(authorTarget())}>
                    <ProfileAvatar name={detail()!.authorName!} url={detail()!.authorAvatar} />
                    <Text class="flex-1 font-semibold text-card-foreground">{detail()!.authorName}</Text>
                  </AppButton>
                  <If when={author() && uid() !== author()}>
                    <RelationEditor compact uid={uid()} target={authorTarget()} initialActive={detail()!.followed} />
                  </If>
                </View>
              </Card>
            </If>
            <View testID="detail-actions" class="flex-row flex-wrap items-center gap-1 rounded-xl bg-card p-2">
              <RelationEditor compact uid={uid()} target={props.target} initialActive={detail()!.bookmarked}/>
              <IconButton icon="download" accessibilityLabel={t("links.Download")} loading={queueing()} onPress={download}/>
              <If when={detail()!.downloadPages}><DownloadPages compact uid={uid()} target={props.target} count={detail()!.downloadPages!}/></If>
              <IconButton icon="message" accessibilityLabel={t("links.Comments")} onPress={() => props.comments(uid(), props.target)}/>
              <If when={saved() !== null}>
                <IconButton icon="clock" variant={saved() ? "tonal" : "ghost"} disabled={changing()}
                  accessibilityLabel={saved() ? t("links.RemoveLater") : t("links.AddLater")} onPress={toggleLater} />
              </If>
              <If when={url() && shareable()}><IconButton icon="share" accessibilityLabel={t("links.ShareLink")} disabled={sharing()} onPress={pressShare}/></If>
            </View>
          </If>
          <If when={!isWork()}>
            <Card>
              <If when={detail()!.background || detail()!.cover}>
                <View testID="detail-banner" class="h-32 overflow-hidden rounded-xl bg-muted">
                  <DiscoveryCover url={(detail()!.background || detail()!.cover)!} detail quiet />
                </View>
              </If>
              <View class="flex-row flex-wrap items-center gap-3">
                <ProfileAvatar name={presentation()!.avatarName} url={detail()!.avatar} size={56} />
                <View class="flex-1 gap-1">
                  <Text role="header" testID="detail-title" class="text-xl font-semibold text-card-foreground">{detail()!.title}</Text>
                  <If when={detail()!.handle}><Text class="text-muted-foreground">{"@" + detail()!.handle}</Text></If>
                  <If when={detail()!.region}><Text class="text-muted-foreground">{detail()!.region}</Text></If>
                </View>
                <If when={props.target.kind === "user" && props.target.id !== uid()}>
                  <RelationEditor compact uid={uid()} target={props.target} initialActive={detail()!.followed} />
                </If>
              </View>
              <If when={presentation()!.summary}><Text class="text-sm text-muted-foreground">{presentation()!.summary}</Text></If>
              <If when={detail()!.watched != null}>
                <AppButton icon="bookmark" label={detail()!.watched ? t("links.Unwatch") : t("links.Watch")}
                  variant={detail()!.watched ? "tonal" : "primary"} loading={updatingWatch()} onPress={setWatch}/>
              </If>
            </Card>
            <If when={detail()!.stats?.length}>
              <Card>
                <SectionHeader title={t("detailUi.Totals")} />
                <Each of={Array.from({length: Math.ceil((detail()!.stats?.length ?? 0) / 3)}, (_, row) => row * 3)}>{start => <View class="flex-row gap-2">
                  <Each of={detail()!.stats!.slice(start(), start()+3)}>{stat =>
                    <View class="flex-1 items-center gap-1 rounded-xl bg-muted p-2">
                      <Text class="text-lg font-semibold text-foreground">{stat().value}</Text>
                      <Text class="text-center text-sm text-muted-foreground">{stat().label}</Text>
                    </View>}
                  </Each>
                </View>}</Each>
              </Card>
            </If>
          </If>
          <If when={presentation()!.description}>
            <Card><SectionHeader title={t("detailUi.Description")} /><Biography text={presentation()!.description!}/></Card>
          </If>
          <If when={detail()!.tags.length}>
            <Card>
              <SectionHeader title={t("detailUi.Tags")} />
              <View class="flex-row flex-wrap gap-2">
                <Each of={detail()!.tags}>{tag => {
                  const translated = detail()!.tagTranslations?.find(pair => pair.name === tag())?.translation;
                  return <Chip label={translated ? "#" + tag() + " · " + translated : "#" + tag()}
                    accessibilityLabel={"#" + tag()} onPress={() => props.search(props.target.kind, tag())} />;
                }}</Each>
              </View>
            </Card>
          </If>
          <If when={presentation()!.links.length}>
            <If when={isWork() && presentation()!.links.every(link => link.target.kind !== "user")}><SectionHeader title={t("detailUi.Series")} /></If>
            <GroupedList>
              <Each of={presentation()!.links}>{link =>
                <ListRow title={link().title} icon={link().target.kind === "user" ? "user" : "layers"}
                  onPress={() => props.open(link().target)}/>}
              </Each>
            </GroupedList>
          </If>
          <CollectionLinks uid={uid()} target={props.target} open={props.collection} />
        </If>
        <If when={props.target.kind === "novel" && uid()}>
          <View class="flex-row flex-wrap gap-2">
            <If when={!detail()}><AppButton icon="book" label={t("links.ReadNovel")} disabled={opening()} onPress={() => readNovel(false)} /></If>
            <AppButton icon="folder" label={t("links.ReadCached")} disabled={opening()} onPress={() => readNovel(true)} />
          </View>
        </If>
        <If when={opening()}><NoticeBar message={props.target.kind === "novel" ? t("links.OpeningNovel") : t("links.OpeningWork")} /></If>
        <If when={feedback()}><NoticeBar message={feedback()} /></If>
      </Scroll>
    </View>
    <BottomSheet title={t("detailUi.More")} testID="detail-actions-sheet" open={more()} onOpenChange={more.set}>
      <GroupedList>
        <ListRow testID="detail-copy-id" icon="copy" title={t("links.CopyId")} onPress={() => chooseCopy(false)}/>
        <If when={url()}>
          <ListRow testID="detail-copy-link" icon="link" title={t("links.CopyLink")} disabled={sharing()} onPress={() => chooseCopy(true)}/>
          <If when={shareable()}><ListRow testID="detail-share-link" icon="share" title={t("links.ShareLink")} disabled={sharing()}
            onPress={() => { more.set(false); void pressShare(); }} /></If>
        </If>
      </GroupedList>
      <If when={detail()}><DetailBlockMenu author={author()} tags={detail()!.tags}
        block={(isAuthor, value) => BlockedUsers.fromDetail(uid(), isAuthor, value)} /></If>
    </BottomSheet>
  </NavPage>;
}
