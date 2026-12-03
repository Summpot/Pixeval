import {watchFolderDownloads} from "./export-folder";
import { followSystemPalette } from "./system-theme";
import {t} from "nsh/i18n";
import { cleanup, effect, horizontalSizeClass, type JSX, lifecycle, mount, openUrl, platform, safeArea, Scroll, signal, Text, untracked, UrlScheme, View } from "nsh";
import { Avatar, Button, createNavStack, MenuButton, NavPage, NavStack, SplitView } from "nsh/base";
import { ReaderSlider } from "./ui/reader-slider";
import { enableAndroidVectorIcons } from "./ui/icon";
import { Window } from "nsh/desktop";
import { Bookshelf, Manga, MobileSession, Novel, NovelPage, OnlineArt, OnlineNovel, Ugoira, UgoiraPlayer } from "pixeval/reader";
import { ComicGallery } from "./gallery";
import { OnlinePageReader, Reader, type PagedWork } from "./reader";
import { ReaderAction, readerBarColor } from "./reader-frame";
import { DownloadedBooks } from "./bookshelf";
import { OrdinaryDownloads } from "./download-queue";
import { QueueSettings } from "./download-settings";
import { NovelContents } from "./novel-contents";
import { markerWriter } from "./novel-marker";
import { adjacentWorks, type ReaderFlow } from "./reader-flow";
import { NovelNeighbours } from "./novel-neighbours";
import { NovelAppearanceSettings } from "./novel-appearance";
import { CacheSettings } from "./cache-settings";
import { BlockedArtists } from "./blocked-users";
import { ReverseImageSearch } from "./image-search";
import {EditHome,HomeFeed,type HomeCard} from "./home-cards";
import {NavigationBar,NavigationMenu} from "./navigation";
import { GuestHome } from "./guest-home";
import { DownloadCenter, SettingsCenter } from "./centers";
import { TabPresentation, type TabScrollProps } from "./ui/surface";
import { AppButton, IconButton } from "./ui/button";
import { EmptyState, ErrorBanner, NoticeBar } from "./ui/controls";
import {Help} from "./help";
import {About} from "./about";
import {Diagnostics} from "pixeval/reader";
import { Subscriptions, type SubscriptionSpec } from "./subscriptions";
import { ImageSearch, MobileSubscriptions } from "pixeval/reader";
import { ApiSettings } from "./request-settings";
import { SettingsTransferPage } from "./settings-transfer";
import { MobileAccounts, PixivLinks } from "pixeval/reader";
import { AccountSettings, profileName, type Accounts } from "./accounts";
import { OwnProfile } from "./account-profile";
import { DiscoverWorks } from "./discovery";
import { type Collection } from "./collections";
import { Spotlight } from "./spotlight";
import { Comments, type CommentRoute } from "./comments";
import { SearchInput, type SearchQuery } from "./search";
import { defaults } from "./search-filters";
import { ActivityList } from "./work-activity";
import { LinkInput, LinkedItem, type LinkTarget } from "./pixiv-links";
import { ArtworkGallery, ArtworkReader, type ArtworkSelection } from "./artwork-gallery";

type ReaderBook = NonNullable<Awaited<ReturnType<typeof Novel.open>>>;
type NovelRoute = ReaderBook & {flow?: ReaderFlow; work?: string; offline?: boolean};
type Route =
  | { name: "library" }
  | { name: "discover"; source?:string; homeCard?:HomeCard; query?: SearchQuery; collection?: Collection }
  | { name:"navigation"; edit:boolean }
  | { name:"settings" | "download-center" }
  | { name:"home-cards"; edit:boolean }
  | { name:"series-menu" }
  | { name:"own-collection"; source:Collection["source"] }
  | { name: "search" }
  | { name: "article"; title: string; url: string }
  | { name: "comments"; comment: CommentRoute }
  | { name: "activity"; later: boolean }
  | { name:"help" }
  | { name:"about" }
  | { name: "image-search"; file?: string; shared?:string }
  | { name: "downloads" }
  | { name: "queue" }
  | { name: "subscriptions"; initial?: SubscriptionSpec }
  | { name: "download-settings" }
  | { name: "cache" }
  | { name: "blocked-users" }
  | { name: "api-settings" }
  | { name: "settings-transfer" }
  | { name: "accounts"; login?: "browser" | "token"; changed: (next: Accounts) => void }
  | { name: "links"; input?: string }
  | { name: "linked-item"; target: LinkTarget; flow?: ReaderFlow }
  | { name: "own-profile"; uid: string }
  | { name: "artworks"; mixed: boolean }
  | { name: "artwork"; selection: ArtworkSelection }
  | { name: "pages"; title: string; pages: number; online?: boolean; work?: string; flow?: ReaderFlow }
  | { name: "online-reader"; book: PagedWork; start: number; flow: ReaderFlow; changed: (book: PagedWork) => void }
  | ({ name: "novel" } & NovelRoute)
  | { name: "animation"; title: string; frames: number; durationMs: number }
  | { name: "reader"; title: string; pages: number; start: number; online?: boolean };

const nav = createNavStack<Route>([{ name: "library" }]);
const accounts = signal<Accounts | null>(null);
const homeProfile = () => accounts()?.activeUid ?? "guest";
const profileLabel = () => accounts()?.activeUid ? profileName(accounts()!) : t("shell.Guest");
const ready = signal(false);
const startupError = signal("");

function changeAccount(next: Accounts) {
  accounts.set(next);
  ready.set(true);
  startupError.set("");
}

function requestLogin(resume: (next: Accounts) => void) {
  nav.push({ name: "accounts", changed: next => { changeAccount(next); resume(next); } });
}

function openLinkedItem(target: LinkTarget, flow?: ReaderFlow) {
  const stack = nav.routes();
  let top = stack[stack.length - 1];
  if (top.name === "accounts" && stack.length > 1) top = stack[stack.length - 2];
  if (top.name === "linked-item" && target.id === top.target.id && target.kind === top.target.kind) return;
  nav.push({ name: "linked-item", target, flow });
}

type WorkSelection = { target: LinkTarget; flow?: ReaderFlow };

function WorkDetail(route: WorkSelection) {
  return <LinkedItem target={route.target}
    readNovel={(book, uid, offline) => nav.push({name:"novel", ...book, work:route.target.id, offline,
      flow:route.flow?.uid === uid ? route.flow : undefined})}
    readArt={(book, uid) => book.animation
      ? nav.push({name:"animation",...book.animation})
      : nav.push({name:"pages",title:book.title,pages:book.pages,online:true,work:route.target.id,
        flow:route.flow?.uid === uid ? route.flow : undefined})}
    comments={(uid,work) => nav.push({name:"comments",comment:{uid,thread:{work,parent:null},title:t("links.Comments")}})}
    collection={collection => nav.push({name:"discover",collection})}
    search={(kind, word) => nav.push({ name: "discover", query: { kind: kind === "novel" ? "novel" : "illust", word, filters: { ...defaults, target: "exact" } } })}
    login={requestLogin}
    open={openLinkedItem} />;
}

function WorkBrowser(props: { visible: () => boolean; list: (open: typeof openLinkedItem) => JSX.Element }) {
  const sidebar = createNavStack(["list"]);
  const detail = createNavStack<WorkSelection | null>([null]);
  let profile = homeProfile();
  effect(() => {
    const next = homeProfile();
    if (next === profile) return;
    const wasGuest = profile === "guest";
    profile = next;
    untracked(() => {
      const selected = detail.routes()[0];
      if (selected) detail.replace(wasGuest ? { ...selected, flow: undefined } : null);
    });
  });
  function select(target: LinkTarget, flow?: ReaderFlow) {
    if (horizontalSizeClass() === "compact") {
      openLinkedItem(target, flow);
      return;
    }
    const selected = detail.routes()[0];
    if (selected?.target.id !== target.id || selected.target.kind !== target.kind) {
      detail.replace({ target, flow });
    }
  }
  // Android considers nested stacks during outer-page transitions. Only the
  // foreground browser should claim Back for its selected detail pane.
  const canCloseDetail = () => props.visible() && horizontalSizeClass() === "regular" && detail.routes()[0] !== null;
  return <NavPage headerVisible={false} popOnBack={!canCloseDetail()} popOnSwipe={!canCloseDetail()}
    onBackPress={() => { if (canCloseDetail()) detail.replace(null); }}>
    <SplitView class="flex-1"
    sidebar={<NavStack state={sidebar}>{() => props.list(select)}</NavStack>}
    detail={<NavStack state={detail}>{item => item
      ? <WorkDetail {...item} />
      : <NavPage title={t("links.Detail")}><View class="flex-1 justify-center bg-background p-4"><EmptyState icon="image" title={t("links.SelectWork")} /></View></NavPage>}
    </NavStack>} />
  </NavPage>;
}

function readBook(book: NonNullable<Awaited<ReturnType<typeof Bookshelf.open>>>, novel: boolean) {
  if (novel) nav.push({ name: "novel", ...book });
  else nav.push({ name: "pages", title: book.title, pages: book.pages });
}

const feeds: Record<string, string> = {
  WorkRecommended: "recommend", WorkRanking: "ranking", WorkBookmarks: "bookmarks",
  WorkFollowing: "following", WorkMyPixiv: "mypixiv", WorkNew: "new",
};
const collections: Record<string, Collection["source"]> = {
  UserFollowing: "following", UserFollower: "followers", UserMyPixiv: "friends",
};
const files: Record<string, "comic" | "novel" | "animation"> = {
  OpenComic: "comic", OpenNovel: "novel", OpenAnimation: "animation",
};
const opening = signal(false);
const fileError = signal("");
async function pickFile(kind: "comic" | "novel" | "animation") {
  if (opening()) return;
  opening.set(true);
  fileError.set("");
  try {
    if (kind === "comic") {
      const book = await Manga.open();
      if (book) nav.push({ name: "pages", ...book });
    } else if (kind === "novel") {
      const book = await Novel.open();
      if (book) nav.push({ name: "novel", ...book });
    } else {
      const animation = await Ugoira.open();
      if (animation) nav.push({ name: "animation", ...animation });
    }
  } catch (error) {
    fileError.set(error instanceof Error ? error.message : String(error));
  } finally {
    opening.set(false);
  }
}

function routeFor(page: string): Route | undefined {
  if (feeds[page]) return { name: "discover", source: feeds[page] };
  if (collections[page]) return { name: "own-collection", source: collections[page] };
  switch (page) {
    case "Search": return { name: "search" };
    case "Download": return { name: "download-center" };
    case "Settings": return { name: "settings" };
    case "Series": return { name: "series-menu" };
    case "BrowsingHistory": case "WatchLater": return { name: "activity", later: page === "WatchLater" };
    case "UserRecommended": case "Spotlight": return {
      name: "discover", collection: { source: page === "Spotlight" ? "spotlight-all" : "recommended", id: "0" },
    };
    case "OpenLink": return { name: "links" };
    case "ImageSearch": return { name: "image-search" };
    case "Accounts": return { name: "accounts", changed: changeAccount };
    case "BrowserLogin": case "TokenLogin": return {
      name: "accounts", login: page === "BrowserLogin" ? "browser" : "token", changed: changeAccount,
    };
    case "EditHome": return { name: "home-cards", edit: true };
    case "EditNavigation": return { name: "navigation", edit: true };
    case "Cache": return { name: "cache" };
    case "ApiSettings": return { name: "api-settings" };
    case "BlockedUsers": return { name: "blocked-users" };
    case "Transfer": return { name: "settings-transfer" };
    case "DownloadSettings": return { name: "download-settings" };
    case "Help": return { name: "help" };
    case "About": return { name: "about" };
    case "LocalFeed": case "Illustrations": return { name: "artworks", mixed: page === "LocalFeed" };
    case "Books": return { name: "downloads" };
    case "Subscriptions": return { name: "subscriptions" };
    case "Queue": return { name: "queue" };
  }
}

function openPage(page: string) {
  if (files[page]) { void pickFile(files[page]); return; }
  const route = routeFor(page);
  if (route) nav.push(route);
}

function OwnCollection(props: { source: Collection["source"] }) {
  const owner = signal<Accounts | null>(null);
  const error = signal("");
  let live = true;
  cleanup(() => { live = false; });
  void MobileAccounts.list().then(next => { if (live) owner.set(next); })
    .catch(e => { if (live) error.set(String(e)); });
  return <>
    <If when={owner()?.activeUid}>{() => renderPage({
      name: "discover", collection: { source: props.source, id: owner()!.activeUid! },
    })}</If>
    <If when={!owner()?.activeUid}><NavPage title={t("works.Lists")}>
      <View class="gap-2 p-4"><Text>{error() || (owner() ? t("works.SignIn") : t("works.AccountLoading"))}</Text>
        <AppButton label={t("works.OpenAccount")} onPress={() => requestLogin(next => { if (live) owner.set(next); })} />
      </View>
    </NavPage></If>
  </>;
}

function HomePanel() {
  return <HomeFeed profile={homeProfile()} open={openLinkedItem}
    list={homeCard=>nav.push({name:"discover",homeCard})} article={(title,url)=>nav.push({name:"article",title,url})}/>;
}

function Home(props: { go: (page: string) => void; scroll?: TabScrollProps }) {
  return <View testID="home-ready" class="flex-1 bg-background">
    <View class="min-h-14 flex-row items-center gap-1 px-3">
      <Text class="flex-1 text-2xl font-semibold text-foreground">{t("navigation.Home")}</Text>
      <If when={accounts()?.activeUid}>
        <AppButton variant="ghost" testID="home-account" accessibilityLabel={t("shell.Account", { name: profileLabel() })}
          onPress={() => props.go("Accounts")} class="px-1">
          <Avatar name={accounts()?.accounts.find(row => row.uid === accounts()?.activeUid)?.name}
            accessibilityLabel="" class="size-8 overflow-hidden rounded-full"
            fallbackClass="items-center justify-center bg-accent text-accent-foreground" />
        </AppButton>
      </If>
      <If when={!accounts()?.activeUid}><IconButton icon="user" testID="home-account"
        accessibilityLabel={t("shell.Account", { name: profileLabel() })} onPress={() => props.go("Accounts")} /></If>
      <IconButton testID="home-edit" icon="edit" accessibilityLabel={t("shell.EditCards")} onPress={() => props.go("EditHome")} />
    </View>
    <Scroll {...(props.scroll ?? {})} class="flex-1" contentClass="gap-3 px-4 pb-4">
      <If when={accounts()?.activeUid}><HomePanel /></If>
      <If when={!accounts()?.activeUid}><GuestHome go={props.go} /></If>
    </Scroll>
  </View>;
}

function DownloadPage(props: { go: (page: string) => void; scroll?: TabScrollProps }) {
  return <NavPage title={t("navigation.Download")}>
    <DownloadCenter go={props.go} scroll={props.scroll} />
    <If when={opening()}><NoticeBar message={t("shell.Opening")} /></If>
    <If when={fileError()}><ErrorBanner message={fileError()} /></If>
  </NavPage>;
}

function Library() {
  const activeTab = signal("Home");
  const visited = signal(["Home"]);
  let barPages: string[] = [];
  let sessionGeneration = 0;
  let owner = homeProfile();
  effect(() => {
    const next = homeProfile();
    if (owner === next) return;
    owner = next;
    untracked(() => {
      visited.set([activeTab()]);
      fileError.set("");
    });
  });
  cleanup(() => { ++sessionGeneration; });
  async function start() {
    const generation = ++sessionGeneration;
    startupError.set("");
    try {
      await MobileSession.start();
      const next = await MobileAccounts.list();
      if (sessionGeneration === generation) changeAccount(next);
    } catch (error) {
      if (sessionGeneration === generation) startupError.set(error instanceof Error ? error.message : String(error));
    }
  }
  void start();
  function select(page: string) {
    if (!visited().includes(page)) visited.set([...visited(), page]);
    activeTab.set(page);
  }
  function menuChanged(pages: string[]) {
    barPages = pages;
    const allowed = new Set(["Home", "More", ...pages]);
    if (!allowed.has(activeTab())) select("Home");
    visited.set(visited().filter(page => allowed.has(page)));
  }
  function go(page: string) {
    if (page === "Home" || page === "More" || barPages.includes(page)) select(page);
    else openPage(page);
  }
  function TabContent(props: { page: string }) {
    // The page directly below a detail must already be drawn for native Back and swipe transitions.
    const visible = () => activeTab() === props.page && nav.routes().length <= 2;
    if (props.page === "Home") {
      // This tab is keyed by profile. The signed-in HomeFeed keeps its loaded cards and requests.
      if (accounts()?.activeUid) return <Home go={go}/>;
      return <TabPresentation visible={visible()}>{scroll => <Home go={go} scroll={scroll}/>}</TabPresentation>;
    }
    const stack = (scroll?: TabScrollProps) => {
      const state = createNavStack([props.page]);
      return <NavStack state={state} class="flex-1">{page => {
        if (page === "More") return <NavPage title={t("navigation.More")}><NavigationMenu edit={false}
          profile={homeProfile()} profileLabel={profileLabel()} visible={visible()} go={go} customize={() => go("EditNavigation")} /></NavPage>;
        if (page === "Download") return <DownloadPage go={go} scroll={scroll} />;
        if (page === "Settings") return <NavPage title={t("navigation.Settings")}><SettingsCenter go={go} scroll={scroll} /></NavPage>;
        const route = routeFor(page);
        return route ? renderPage(route, () => activeTab() === page && nav.routes().length === 1) : null;
      }}</NavStack>;
    };
    if (props.page === "Download" || props.page === "Settings") {
      return <TabPresentation visible={visible()}>{stack}</TabPresentation>;
    }
    return stack();
  }
  const canReturnHome = () => nav.routes().at(-1)?.name === "library" && activeTab() !== "Home";
  return <NavPage headerVisible={false} popOnBack={!canReturnHome()} popOnSwipe={!canReturnHome()}
    onBackPress={() => { if (canReturnHome()) select("Home"); }}>
    <If when={!ready()}><View class="flex-1 justify-center gap-3 bg-background p-4">
      <If when={!startupError()}><NoticeBar message={t("shell.OpeningProfile")} /></If>
      <If when={startupError()}><ErrorBanner message={t("shell.ProfileError", { name: startupError() })}
        action={<AppButton label={t("shell.Retry")} onPress={start} />} />
        <AppButton label={t("shell.Account", { name: profileLabel() })} onPress={() => openPage("Accounts")} />
      </If>
    </View></If>
    <If when={ready()}>
      <View class={horizontalSizeClass() === "regular" ? "flex-1 flex-row bg-background" : "flex-1 flex-col-reverse bg-background"}
        style={{ paddingTop: safeArea().top }}>
        <NavigationBar profile={homeProfile()} active={activeTab()} rail={horizontalSizeClass() === "regular"}
          go={select} onEntriesChange={menuChanged} />
        <View class="flex-1" style={{ paddingBottom: horizontalSizeClass() === "regular" ? safeArea().bottom : 0 }}>
          <Each of={visited().map(page => ({ page, owner: homeProfile() }))} key={tab => `${tab.owner}/${tab.page}`}>
            {tab => {
              const page = tab().page;
              // These three presentations already detach when hidden. Account changes replace the keyed tab.
              if (page === "Download" || page === "Settings" || (page === "Home" && !accounts()?.activeUid)) {
                return <TabContent page={page}/>;
              }
              return <View class="flex-1" style={{ display: activeTab() === page ? "flex" : "none" }}>
                <TabContent page={page}/>
              </View>;
            }}
          </Each>
        </View>
      </View>
    </If>
  </NavPage>;
}

function AnimationReader(props: { title: string; frames: number; durationMs: number; close: () => void }) {
  const current = signal(0);
  const start = signal(0);
  const playing = signal(props.frames > 1);
  const revision = signal(0);
  const error = signal("");
  function playFrom(frame: number, play: boolean) {
    error.set("");
    start.set(frame);
    playing.set(play && props.frames > 1);
    revision.set(revision() + 1);
  }
  effect(() => {
    if (lifecycle() !== "active" && playing()) {
      start.set(current());
      playing.set(false);
    }
  });
  cleanup(() => Ugoira.close());
  return (
    <NavPage title={props.title} headerVisible={false}>
      <View class="flex-1">
        <View testID="ugoira-canvas" class="absolute inset-0 bg-black">
          <UgoiraPlayer start={start()} playing={playing()} revision={revision()}
            onFrame={({ value }) => current.set(value)} onFailure={({ value }) => error.set(value)} />
        </View>
        <View class="absolute left-0 right-0 top-0 flex-row items-center px-2"
          style={{ paddingTop: safeArea().top, backgroundColor: readerBarColor }}>
          <ReaderAction id="ugoira-close" icon="back" label={t("readerUi.Back")} press={props.close} />
          <Text class="flex-1 truncate px-1 text-base font-semibold text-white">{props.title}</Text>
        </View>
        <View testID="ugoira-controls" class="absolute bottom-0 left-0 right-0 px-3 pt-2"
          style={{ paddingBottom: safeArea().bottom + 4, backgroundColor: readerBarColor }}>
          <If when={error()}><Text class="text-sm text-white" accessibilityLiveRegion="polite">{error()}</Text></If>
          <Text testID="ugoira-position" class="text-sm font-semibold text-white">
            {t("reader.FrameTime", {frame: current() + 1, total: props.frames, ms: props.durationMs})}
          </Text>
          <View class="flex-row items-center gap-2">
            <ReaderAction id="ugoira-play-pause" icon={playing() && !error() ? "pause" : "play"}
              label={playing() && !error() ? t("reader.Pause") : t("reader.Play")} disabled={props.frames === 1}
              press={() => playFrom(current(), !playing() || !!error())} />
            <ReaderSlider testID="ugoira-seek" value={current()} min={0} max={Math.max(1, props.frames - 1)}
              step={1} disabled={props.frames === 1}
              onChange={({ value }) => playFrom(Number(value), false)}
              accessibilityLabel={t("reader.SeekFrame")} class="flex-1" onDarkCanvas />
            <ReaderAction id="ugoira-replay" icon="refresh" label={t("reader.Replay")} press={() => playFrom(0, true)} />
          </View>
        </View>
      </View>
    </NavPage>
  );
}

function NovelReader(props: NovelRoute) {
  const current = signal<ReaderBook>(props);
  let work = props.work ?? "";
  const busy = signal(false), message = signal("");
  let active = true;
  cleanup(() => { active = false; OnlineNovel.cancel(); Novel.close(); });

  async function change(uid: string, id: string, offline: boolean) {
    if (busy()) return;
    busy.set(true);
    message.set("");
    try {
      const book = await OnlineNovel.open(uid, id, offline);
      if (active && book) { work = id; current.set(book); }
    } catch (error) {
      if (active) message.set(String(error));
    } finally {
      if (active) busy.set(false);
    }
  }
  return <NavPage title={current().title}>
    <Each of={[current()]} key={book => book.identity}>{book => {
      const position = signal({ page: book().start, mount: 0 });
      const page = () => position().page;
      let finishSelection: (() => void) | undefined;
      const series = book().series;
      const neighbours = adjacentWorks(props.flow, work);
      const markerError=signal("");
      let touched=false, live=true;
      const writer=markerWriter(p=>OnlineNovel.setMarker(book().identity,p),error=>markerError.set(error));
      cleanup(()=>{live=false;writer.close();});
      function go(next:number, freshReader = false) {
        if(next===page() || next<0 || next>=book().pages)return;
        touched=true;
        markerError.set("");
        position.set({ page: next, mount: position().mount + (freshReader ? 1 : 0) });
        if(book().syncMarker)writer.change(next);
      }
      function chooseChapter(next: number, mounted?: () => void) {
        if (next === page() || next < 0 || next >= book().pages) { mounted?.(); return; }
        if (mounted) {
          // The old WebView may still display its last composed frame after its HTML changes.
          // A directory jump gets a new reader which can only load the selected chapter.
          finishSelection = mounted;
        }
        go(next, !!mounted);
      }
      async function restoreMarker(){
        try {
          const saved=await OnlineNovel.lookupMarker(book().identity);
          if(live && !touched && saved!=null){position.set({ ...position(), page: saved });markerError.set("");}
        }catch(e){if(live && !touched)markerError.set(String(e));}
      }
      if(book().lookupMarker)void restoreMarker();
      const entries = (["previous", "next"] as const).flatMap(direction => {
        const choices = [];
        const listItem = neighbours[direction];
        if (props.flow && listItem) choices.push({id:"list-"+direction, label:t(direction === "next" ? "reader.NextList" : "reader.PrevList", {title: listItem.title}),
          disabled:false, uid:props.flow.uid, work:listItem.id, offline:!!props.offline});
        const seriesItem = series?.[direction];
        if (series && seriesItem) choices.push({id:"series-"+direction,
          label:t(direction === "next" ? "reader.NextSeries" : "reader.PrevSeries", {title: seriesItem.title}) + (seriesItem.readable ? "" : " · "+(seriesItem.reason || t("reader.Unavailable"))),
          disabled:!seriesItem.readable, uid:series.uid, work:seriesItem.id, offline:series.offline});
        return choices;
      });
      return <View class="flex-1">
        <Each of={[position().mount]} key={mount => mount}>{mount => {
          const generation = mount();
          const isCurrent = () => live && generation === position().mount;
          return <View class="flex-1" onLayout={({bounds}) => {
            if (!isCurrent() || !bounds.size.width || !bounds.size.height) return;
            const finish = finishSelection;
            finishSelection = undefined;
            finish?.();
          }}>
            <NovelPage identity={book().identity} page={page()} onJump={({value}) => { if (isCurrent()) go(value); }}
              onLink={async ({value}) => {
                if (!isCurrent()) return;
                try {
                  const result = await openUrl(value);
                  if (isCurrent()) message.set(result.opened ? "" : t("reader.NoBrowser"));
                } catch (error) { if (isCurrent()) message.set(String(error)); }
              }} />
          </View>;
        }}</Each>
        <View testID="novel-toolbar" class="flex-row flex-wrap items-center justify-between gap-1 border-t border-border bg-card px-2 py-1"
          style={{paddingBottom: platform.os === "android" ? 4 : Math.max(4, safeArea().bottom)}}>
          <IconButton icon="back" testID="novel-previous" accessibilityLabel={t("reader.PrevPage")} disabled={page() === 0} onPress={() => go(page() - 1)}/>
          <NovelContents page={page()} titles={book().chapterTitles} choose={chooseChapter}
            identity={book().identity} title={book().title} />
          <If when={entries.length > 0}><NovelNeighbours entries={entries} busy={busy()}
            choose={item => void change(item.uid, item.work, item.offline)} /></If>
          <NovelAppearanceSettings />
          <IconButton icon="chevron-right" testID="novel-next" accessibilityLabel={t("reader.NextPage")} disabled={page() + 1 === book().pages} onPress={() => go(page() + 1)}/>
        </View>
        <If when={markerError()}><View class="px-3"><Text>{t("reader.Progress", {error: markerError()})}</Text>
          <AppButton variant="outline" icon="refresh" label={t("reader.RetryProgress")} onPress={()=>{markerError.set("");if(touched)writer.change(page());else void restoreMarker();}}/></View></If>
      </View>;
    }}</Each>
    <If when={message()}><Text class="p-2">{message()}</Text></If>
  </NavPage>;
}

function immersiveReaderOnTop() {
  const name = nav.routes().at(-1)!.name;
  return ["artwork", "online-reader", "reader", "animation"].includes(name);
}

function coveredGalleryInset(route: Route) {
  // A pushed gallery keeps its ordinary viewport when a reader expands the shared stack.
  return platform.os === "android" && nav.routes().indexOf(route) > 0 && immersiveReaderOnTop()
    ? safeArea().bottom : 0;
}

function Pages(props: { title: string; pages: number; online?: boolean; work?: string; flow?: ReaderFlow; bottomInset: number }) {
  const current = signal<PagedWork>({id:props.work ?? "", title:props.title, pages:props.pages});
  cleanup(() => Manga.close());
  return (
    <NavPage title={current().title} style={{ paddingBottom: props.bottomInset }}>
      <Each of={[current()]} key={item => item.id}>{item => <ComicGallery pages={item().pages} open={page => {
        if (props.flow) nav.push({name:"online-reader", book:item(), start:page, flow:props.flow, changed:book => current.set(book)});
        else nav.push({ name:"reader", title:item().title, pages:item().pages, start:page, online:props.online });
      }}/> }</Each>
    </NavPage>
  );
}

function renderPage(route: Route, visible = () => nav.routes().at(-1) === route): JSX.Element {
  switch (route.name) {
    case "library": return <Library />;
    case "activity":
      return <WorkBrowser visible={visible} list={open => <ActivityList later={route.later} visible={visible()} open={open} />} />;
    case "search":
      return <WorkBrowser visible={visible} list={open => <SearchInput open={open} login={requestLogin}
        results={query => nav.push({ name: "discover", query })} />} />;
    case "own-collection": return <OwnCollection source={route.source} />;
    case "settings": return <NavPage title={t("navigation.Settings")}><SettingsCenter go={openPage} /></NavPage>;
    case "download-center": return <DownloadPage go={openPage} />;
    case "series-menu":
      return <NavPage title={t("navigation.Series")}><View class="gap-2 p-4">
        <AppButton label={t("discovery.WatchedManga")} icon="layers" onPress={() => nav.push({ name: "own-collection", source: "watching-manga" })} />
        <AppButton label={t("discovery.WatchedNovels")} icon="book" onPress={() => nav.push({ name: "own-collection", source: "watching-novels" })} />
      </View></NavPage>;
    case "home-cards":
      return route.edit ? <EditHome preview={() => nav.push({ name: "home-cards", edit: false })} />
        : <NavPage title={t("shell.HomeCards")}><Scroll class="flex-1 bg-background" contentClass="p-4"><HomePanel /></Scroll></NavPage>;
    case "navigation":
      return <NavigationMenu edit={route.edit} go={openPage} customize={() => nav.push({ name: "navigation", edit: true })} />;
    case "discover":
      return <WorkBrowser visible={visible} list={open => <DiscoverWorks open={open} source={route.source} homeCard={route.homeCard}
        query={route.query} collection={route.collection} login={requestLogin}
        subscribe={initial => nav.push({ name: "subscriptions", initial })}
        article={(title, url) => nav.push({ name: "article", title, url })} />} />;
    case "subscriptions": return <Subscriptions initial={route.initial} />;
    case "queue": return <OrdinaryDownloads open={openLinkedItem} settings={() => nav.push({ name: "download-settings" })} />;
    case "download-settings": return <QueueSettings />;
    case "article": return <Spotlight title={route.title} url={route.url} open={openLinkedItem} />;
    case "comments": return <Comments route={route.comment} open={openLinkedItem} thread={comment => nav.push({ name: "comments", comment })} />;
    case "cache": return <CacheSettings />;
    case "blocked-users": return <BlockedArtists />;
    case "api-settings": return <ApiSettings />;
    case "settings-transfer": return <SettingsTransferPage />;
    case "links": return <LinkInput initial={route.input} open={openLinkedItem} />;
    case "linked-item": return <WorkDetail {...route} />;
    case "accounts":
      return <AccountSettings changed={route.changed} login={route.login} close={() => nav.pop()}
        showProfile={uid => nav.push({ name: "own-profile", uid })} />;
    case "own-profile": return <OwnProfile uid={route.uid} collection={collection => nav.push({ name: "discover", collection })} />;
    case "artworks":
      return <ArtworkGallery mixed={route.mixed} readBook={readBook} bottomInset={coveredGalleryInset(route)}
        play={animation => nav.push({ name: "animation", ...animation })}
        read={selection => nav.push({ name: "artwork", selection })} />;
    case "artwork": return <ArtworkReader {...route.selection} close={() => nav.pop()} imageSearch={file => nav.push({ name: "image-search", file })} />;
    case "image-search": return <ReverseImageSearch file={route.file} shared={route.shared} open={openLinkedItem} />;
    case "help": return <Help />;
    case "about": return <About />;
    case "downloads": return <DownloadedBooks read={readBook} />;
    case "pages": return <Pages {...route} bottomInset={coveredGalleryInset(route)} />;
    case "online-reader": return <OnlinePageReader {...route} close={() => nav.pop()} open={(uid, id) => OnlineArt.openPages(uid, id)} />;
    case "novel": return <NovelReader {...route} />;
    case "animation": return <AnimationReader title={route.title} frames={route.frames} durationMs={route.durationMs} close={() => nav.pop()} />;
    case "reader": return <Reader {...route} close={() => nav.pop()} />;
  }
}

mount(() => {
  if (platform.os === "android" && "supportsVectorIcons" in MobileSession &&
      typeof MobileSession.supportsVectorIcons === "function" && MobileSession.supportsVectorIcons()) {
    enableAndroidVectorIcons();
  }
  followSystemPalette();
  watchFolderDownloads(homeProfile);
  effect(()=>{void Diagnostics.event(lifecycle());});
  let scheduler = Promise.resolve();
  effect(() => {
    const active = lifecycle() === "active", owner = homeProfile();
    if (owner !== "guest") scheduler = scheduler.then(() => MobileSubscriptions.foreground(active)).catch(() => {});
  });
  let pending = Promise.resolve();
  async function openSystemShare(url: string) {
      const prefix="pixeval://shared-image/";
      if(url.startsWith(prefix)){
        const key=url.slice(prefix.length);
        try {if(await ImageSearch.receive(key))nav.push({name:"image-search",shared:key});}
        catch {nav.push({name:"image-search",shared:"unsupported"});}
        return;
      }
      try {
        const target = await PixivLinks.fromSystem(url);
        if (target) openLinkedItem(target);
      }
      catch {
        const top = nav.routes()[nav.routes().length - 1];
        const input = url.startsWith("pixeval://shared-text/") ? "" : url;
        if (top.name !== "links" || top.input !== input) nav.push({ name: "links", input });
      }
  }
  UrlScheme.on("open", ({url}) => { pending = pending.then(() => openSystemShare(url)); });
  if (platform.os === "ios") {
    let openedDepth = 0;
    const wake = signal(0);
    const stop = PixivLinks.observeShares(() => wake.set(wake() + 1));
    cleanup(stop);
    effect(() => {
      const depth = nav.routes().length;
      wake();
      if (lifecycle() !== "active" || (openedDepth && depth >= openedDepth)) return;
      pending = pending.then(async () => {
        if (lifecycle() !== "active" || (openedDepth && nav.routes().length >= openedDepth)) return;
        const url = await PixivLinks.pendingShare();
        if (!url || lifecycle() !== "active") return;
        const before = nav.routes().length;
        await openSystemShare(url);
        const after = nav.routes().length;
        openedDepth = after > before ? after : 0;
      }).catch(() => {});
    });
  }
  return (
  <Window id="main">
    <View class="flex-1" style={{paddingBottom: platform.os === "android" && nav.routes().length > 1
      && !immersiveReaderOnTop() ? safeArea().bottom : 0}}>
    <NavStack state={nav} style={{ flex: 1 }}>
      {route => renderPage(route)}
    </NavStack>
    </View>
  </Window>
  );
});
