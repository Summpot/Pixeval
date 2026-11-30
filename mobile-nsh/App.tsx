import {watchFolderDownloads} from "./export-folder";
import { followSystemPalette } from "./system-theme";
import {t} from "nsh/i18n";
import { cleanup, effect, horizontalSizeClass, type JSX, lifecycle, mount, openUrl, platform, safeArea, Scroll, signal, Text, untracked, UrlScheme, View } from "nsh";
import { Button, createNavStack, MenuButton, NavPage, NavStack, Slider, SplitView } from "nsh/base";
import { Window } from "nsh/desktop";
import { Bookshelf, Manga, MobileSession, Novel, NovelPage, OnlineArt, OnlineNovel, Ugoira, UgoiraPlayer } from "pixeval/reader";
import { ComicGallery } from "./gallery";
import { OnlinePageReader, Reader, type PagedWork } from "./reader";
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
  | { name:"settings" }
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
  | { name: "accounts"; changed: (next: Accounts) => void }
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
const homeProfile = signal("本地访客");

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
    login={(resume) => nav.push({ name: "accounts", changed: (next) => { homeProfile.set(profileName(next)); resume(next); } })}
    open={openLinkedItem} />;
}

function WorkBrowser(props: { list: (open: typeof openLinkedItem) => JSX.Element }) {
  const sidebar = createNavStack(["list"]);
  const detail = createNavStack<WorkSelection | null>([null]);
  let profile = homeProfile();
  effect(() => {
    const next = homeProfile();
    if (next === profile) return;
    const wasGuest = profile === "本地访客";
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
  const showingDetail = () => horizontalSizeClass() === "regular" && detail.routes()[0] !== null;
  return <NavPage headerVisible={false} popOnBack={!showingDetail()} popOnSwipe={!showingDetail()}
    onBackPress={() => { if (showingDetail()) detail.replace(null); }}>
    <SplitView class="flex-1"
    sidebar={<NavStack state={sidebar}>{() => props.list(select)}</NavStack>}
    detail={<NavStack state={detail}>{item => item
      ? <WorkDetail {...item} />
      : <NavPage title={t("links.Detail")}><Text class="p-4">{t("links.SelectWork")}</Text></NavPage>}
    </NavStack>} />
  </NavPage>;
}

function readBook(book: NonNullable<Awaited<ReturnType<typeof Bookshelf.open>>>, novel: boolean) {
  if (novel) nav.push({ name: "novel", ...book });
  else nav.push({ name: "pages", title: book.title, pages: book.pages });
}

function openMenuPage(page:string) {
  const feeds:Record<string,string>={WorkRecommended:"recommend",WorkRanking:"ranking",WorkBookmarks:"bookmarks",WorkFollowing:"following",WorkMyPixiv:"mypixiv",WorkNew:"new"};
  const relations:Record<string,Collection["source"]>={UserFollowing:"following",UserFollower:"followers",UserMyPixiv:"friends"};
  if(feeds[page]){nav.push({name:"discover",source:feeds[page]});return;}
  if(relations[page]){nav.push({name:"own-collection",source:relations[page]});return;}
  switch(page){
    case "Home": nav.push({name:"home-cards",edit:false});break;
    case "Search": nav.push({name:"search"});break;
    case "Download": nav.push({name:"queue"});break;
    case "Settings": nav.push({name:"settings"});break;
    case "Series": nav.push({name:"series-menu"});break;
    case "BrowsingHistory": case "WatchLater": nav.push({name:"activity",later:page==="WatchLater"});break;
    case "UserRecommended":case "Spotlight":nav.push({name:"discover",collection:{source:page==="Spotlight"?"spotlight-all":"recommended",id:"0"}});break;
  }
}

function OwnCollection(props:{source:Collection["source"]}){
  const message=signal(t("works.AccountLoading"));let live=true;cleanup(()=>{live=false;});
  function enter(accounts:Accounts){
    if(!live)return;
    if(accounts.activeUid)nav.replace({name:"discover",collection:{source:props.source,id:accounts.activeUid}});
    else message.set(t("works.SignIn"));
  }
  void MobileAccounts.list().then(enter).catch(e=>{if(live)message.set(String(e));});
  return <NavPage title={t("works.Lists")}><View class="gap-2 p-4"><Text>{message()}</Text>
    <Button class="min-h-11" onPress={()=>nav.push({name:"accounts",changed:next=>{homeProfile.set(profileName(next));void Promise.resolve().then(()=>enter(next));}})}><Text>{t("works.OpenAccount")}</Text></Button>
  </View></NavPage>;
}

function HomePanel() {
  return <HomeFeed profile={homeProfile()} edit={()=>nav.push({name:"home-cards",edit:true})} open={openLinkedItem}
    list={homeCard=>nav.push({name:"discover",homeCard})} article={(title,url)=>nav.push({name:"article",title,url})}/>;
}

function Library() {
  const ready = signal(false);
  const startupError = signal("");
  const opening = signal(false);
  const error = signal("");
  async function startSession() {
    startupError.set("");
    try {
      await MobileSession.start();
      homeProfile.set(profileName(await MobileAccounts.list()));
      ready.set(true);
    } catch (failure) {
      startupError.set(failure instanceof Error ? failure.message : String(failure));
    }
  }
  void startSession();
  async function openBook(kind: "comic" | "novel" | "animation") {
    if (opening()) return;
    opening.set(true);
    error.set("");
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
    } catch (failure) {
      error.set(failure instanceof Error ? failure.message : String(failure));
    } finally {
      opening.set(false);
    }
  }
  return (
    <NavPage title={t("navigation.Home")}>
      <Scroll class="flex-1" contentClass="grow justify-center gap-4 p-6">
        <If when={!ready() && !startupError()}><Text>{t("shell.OpeningProfile")}</Text></If>
        <If when={startupError()}>
          <Text>{t("shell.ProfileError", {name: startupError()})}</Text>
          <Button class="min-h-11 justify-center" onPress={startSession}><Text>{t("shell.Retry")}</Text></Button>
        </If>
        <If when={ready()}>
          <If when={homeProfile()!=="本地访客"}><HomePanel/></If>
          <If when={homeProfile()==="本地访客"}><Button class="min-h-11" onPress={()=>nav.push({name:"home-cards",edit:false})}><Text>{t("shell.HomeCards")}</Text></Button></If>
          <Text class="text-xl font-semibold">{t("shell.DownloadedWorks")}</Text>
          <Button class="min-h-11 justify-center" disabled={opening()} onPress={() => nav.push({ name: "artworks", mixed: true })}>
            <Text>{t("shell.LocalFeed")}</Text>
          </Button>
          <Button class="min-h-11 justify-center" disabled={opening()} onPress={() => nav.push({ name: "artworks", mixed: false })}>
            <Text>{t("shell.Illustrations")}</Text>
          </Button>
          <Button testID="library-ordinary-queue" class="min-h-11 justify-center" disabled={opening()} onPress={() => nav.push({ name: "queue" })}>
            <Text>{t("shell.Queue")}</Text>
          </Button>
          <Button class="min-h-11 justify-center" disabled={opening()} onPress={() => nav.push({ name: "subscriptions" })}>
            <Text>{t("shell.Subscriptions")}</Text>
          </Button>
          <Button class="min-h-11 justify-center" disabled={opening()} onPress={() => nav.push({ name: "downloads" })}>
            <Text>{t("shell.Books")}</Text>
          </Button>
          <Text>{t("shell.BookHint")}</Text>
          <Button class="min-h-11 justify-center" disabled={opening()} onPress={() => openBook("comic")}>
            <Text>{t("shell.OpenComic")}</Text>
          </Button>
          <Button class="min-h-11 justify-center" disabled={opening()} onPress={() => openBook("novel")}>
            <Text>{t("shell.OpenNovel")}</Text>
          </Button>
          <Button class="min-h-11 justify-center" disabled={opening()} onPress={() => openBook("animation")}>
            <Text>{t("shell.OpenAnimation")}</Text>
          </Button>
          <Text>{t("shell.AnimationHint")}</Text>
          <Button class="min-h-11 justify-center" disabled={opening()} onPress={() => nav.push({ name: "cache" })}>
            <Text>{t("shell.Cache")}</Text>
          </Button>
          <Button class="min-h-11 justify-center" disabled={opening()} onPress={() => nav.push({ name: "blocked-users" })}>
            <Text>{t("shell.BlockedUsers")}</Text>
          </Button>
          <Button class="min-h-11 justify-center" disabled={opening()} onPress={() => nav.push({ name: "api-settings" })}>
            <Text>{t("shell.Api")}</Text>
          </Button>
          <If when={opening()}><Text>{t("shell.Opening")}</Text></If>
          <If when={error()}><Text>{error()}</Text></If>
        </If>
        <Button class="min-h-11 justify-center" disabled={opening()} onPress={() => nav.push({
          name: "accounts", changed: (next) => {
            homeProfile.set(profileName(next)); ready.set(true); startupError.set("");
          },
        })}><Text>{t("shell.Account", {name: homeProfile() === "本地访客" ? t("shell.Guest") : homeProfile()})}</Text></Button>
        <Button class="min-h-11 justify-center" onPress={() => nav.push({ name: "links" })}><Text>{t("shell.OpenLink")}</Text></Button>
        <Button class="min-h-11 justify-center" onPress={() => nav.push({ name: "discover" })}><Text>{t("shell.Discover")}</Text></Button>
        <Button class="min-h-11 justify-center" onPress={() => nav.push({ name: "discover", collection: {source:"recommended", id:"0"} })}><Text>{t("navigation.UserRecommended")}</Text></Button>
        <Button class="min-h-11 justify-center" onPress={() => nav.push({ name: "discover", collection: {source:"spotlight-all", id:"0"} })}><Text>{t("shell.Spotlights")}</Text></Button>
        <Button class="min-h-11 justify-center" onPress={() => nav.push({ name: "search" })}><Text>{t("shell.Search")}</Text></Button>
        <Button class="min-h-11 justify-center" onPress={() => nav.push({ name: "image-search" })}><Text>{t("shell.ImageSearch")}</Text></Button>
        <Button class="min-h-11 justify-center" onPress={() => nav.push({ name: "activity", later: true })}><Text>{t("navigation.WatchLater")}</Text></Button>
        <Button class="min-h-11 justify-center" onPress={() => nav.push({ name: "activity", later: false })}><Text>{t("navigation.BrowsingHistory")}</Text></Button>
        <Button class="min-h-11 justify-center" onPress={()=>nav.push({name:"help"})}><Text>{t("shell.Help")}</Text></Button>
      </Scroll>
      <If when={ready()}><NavigationBar profile={homeProfile()} go={openMenuPage} more={()=>nav.push({name:"navigation",edit:false})}/></If>
    </NavPage>
  );
}

function AnimationReader(props: { title: string; frames: number; durationMs: number }) {
  const current = signal(0);
  const start = signal(0);
  const playing = signal(true);
  const revision = signal(0);
  const error = signal("");
  function playFrom(frame: number, play: boolean) {
    error.set("");
    start.set(frame);
    playing.set(play);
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
    <NavPage title={props.title}>
      <UgoiraPlayer start={start()} playing={playing()} revision={revision()}
        onFrame={({ value }) => current.set(value)} onFailure={({ value }) => error.set(value)} />
      <View class="gap-2 p-3">
        <If when={error()}><Text>{error()}</Text></If>
        <Text>{t("reader.FrameTime", {frame: current() + 1, total: props.frames, ms: props.durationMs})}</Text>
        <If when={props.frames > 1}>
          <Slider value={current()} min={0} max={props.frames - 1} step={1}
            onChange={({ value }) => playFrom(Number(value), false)}
            accessibilityLabel={t("reader.SeekFrame")} class="h-11 justify-center"
            trackClass="h-11 justify-center px-2" indicatorClass="h-2 rounded-full bg-muted" rangeClass="h-full rounded-full bg-primary"
            thumbClass="size-5 rounded-full bg-primary" />
        </If>
        <View class="flex-row justify-between">
          <Button class="min-h-11 min-w-20 items-center justify-center" disabled={props.frames === 1} onPress={() => playFrom(current(), !playing() || !!error())}>
            <Text>{playing() && !error() ? t("reader.Pause") : t("reader.Play")}</Text>
          </Button>
          <Button class="min-h-11 min-w-20 items-center justify-center" onPress={() => playFrom(0, true)}><Text>{t("reader.Replay")}</Text></Button>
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
      const page = signal(book().start);
      const series = book().series;
      const neighbours = adjacentWorks(props.flow, work);
      const markerError=signal("");
      let touched=false, live=true;
      const writer=markerWriter(p=>OnlineNovel.setMarker(book().identity,p),error=>markerError.set(error));
      cleanup(()=>{live=false;writer.close();});
      function go(next:number) {
        if(next===page() || next<0 || next>=book().pages)return;
        touched=true;
        markerError.set("");
        page.set(next);
        if(book().syncMarker)writer.change(next);
      }
      async function restoreMarker(){
        try {
          const saved=await OnlineNovel.lookupMarker(book().identity);
          if(live && !touched && saved!=null){page.set(saved);markerError.set("");}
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
        <NovelPage identity={book().identity} page={page()} onJump={({value}) => go(value)}
          onLink={async ({value}) => {
            try {
              const result = await openUrl(value);
              if (live) message.set(result.opened ? "" : t("reader.NoBrowser"));
            } catch (error) { if (live) message.set(String(error)); }
          }} />
        <View class="flex-row flex-wrap items-center justify-between gap-y-1 p-3">
          <Button class="min-h-11" disabled={page() === 0} onPress={() => go(page() - 1)}><Text>{t("reader.PrevPage")}</Text></Button>
          <NovelContents page={page()} titles={book().chapterTitles} choose={go}
            identity={book().identity} title={book().title} />
          <If when={entries.length > 0}><NovelNeighbours entries={entries} busy={busy()}
            choose={item => void change(item.uid, item.work, item.offline)} /></If>
          <NovelAppearanceSettings />
          <Button class="min-h-11" disabled={page() + 1 === book().pages} onPress={() => go(page() + 1)}><Text>{t("reader.NextPage")}</Text></Button>
        </View>
        <If when={markerError()}><View class="px-3"><Text>{t("reader.Progress", {error: markerError()})}</Text>
          <Button class="min-h-11" onPress={()=>{markerError.set("");if(touched)writer.change(page());else void restoreMarker();}}>
            <Text>{t("reader.RetryProgress")}</Text></Button></View></If>
      </View>;
    }}</Each>
    <If when={message()}><Text class="p-2">{message()}</Text></If>
  </NavPage>;
}

function Pages(props: { title: string; pages: number; online?: boolean; work?: string; flow?: ReaderFlow }) {
  const current = signal<PagedWork>({id:props.work ?? "", title:props.title, pages:props.pages});
  cleanup(() => Manga.close());
  return (
    <NavPage title={current().title}>
      <Each of={[current()]} key={item => item.id}>{item => <ComicGallery pages={item().pages} open={page => {
        if (props.flow) nav.push({name:"online-reader", book:item(), start:page, flow:props.flow, changed:book => current.set(book)});
        else nav.push({ name:"reader", title:item().title, pages:item().pages, start:page, online:props.online });
      }}/> }</Each>
    </NavPage>
  );
}

mount(() => {
  followSystemPalette();
  watchFolderDownloads(homeProfile);
  effect(()=>{void Diagnostics.event(lifecycle());});
  let scheduler = Promise.resolve();
  effect(() => {
    const active = lifecycle() === "active", owner = homeProfile();
    if (owner !== "本地访客") scheduler = scheduler.then(() => MobileSubscriptions.foreground(active)).catch(() => {});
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
    <View class="flex-1" style={{paddingBottom: platform.os === "android" ? safeArea().bottom : 0}}>
    <NavStack state={nav} style={{ flex: 1 }}>
      {(route) => {
        switch (route.name) {
          case "library": return <Library />;
          case "activity": return <WorkBrowser list={open => <ActivityList later={route.later} visible={nav.routes()[nav.routes().length - 1].name === "activity"} open={open} />} />;
          case "search": return <WorkBrowser list={open => <SearchInput open={open} results={query => nav.push({ name: "discover", query })}
            login={(resume) => nav.push({ name: "accounts", changed: (next) => { homeProfile.set(profileName(next)); resume(next); } })} />} />;
          case "own-collection": return <OwnCollection source={route.source}/>;
          case "settings": return <NavPage title={t("navigation.Settings")}><Scroll class="flex-1" contentClass="gap-2 p-4">
            <Button class="min-h-11" onPress={()=>nav.push({name:"api-settings"})}><Text>{t("shell.Api")}</Text></Button>
            <Button class="min-h-11" onPress={()=>nav.push({name:"cache"})}><Text>{t("data.Title")}</Text></Button>
            <Button class="min-h-11" onPress={()=>nav.push({name:"settings-transfer"})}><Text>{t("shell.Transfer")}</Text></Button>
            <Button class="min-h-11" onPress={()=>nav.push({name:"blocked-users"})}><Text>{t("shell.BlockedUsers")}</Text></Button>
            <Button class="min-h-11" onPress={()=>nav.push({name:"download-settings"})}><Text>{t("shell.DownloadSettings")}</Text></Button>
            <Button class="min-h-11" onPress={()=>nav.push({name:"navigation",edit:true})}><Text>{t("navigation.Edit")}</Text></Button>
            <Button class="min-h-11" onPress={()=>nav.push({name:"help"})}><Text>{t("shell.Help")}</Text></Button>
            <Button class="min-h-11" onPress={()=>nav.push({name:"about"})}><Text>{t("shell.About")}</Text></Button>
            <Button class="min-h-11" onPress={()=>nav.push({name:"home-cards",edit:true})}><Text>{t("shell.EditCards")}</Text></Button>
          </Scroll></NavPage>;
          case "series-menu": return <NavPage title={t("navigation.Series")}><View class="gap-2 p-4">
            <Button class="min-h-11" onPress={()=>nav.push({name:"own-collection",source:"watching-manga"})}><Text>{t("discovery.WatchedManga")}</Text></Button>
            <Button class="min-h-11" onPress={()=>nav.push({name:"own-collection",source:"watching-novels"})}><Text>{t("discovery.WatchedNovels")}</Text></Button>
          </View></NavPage>;
          case "home-cards": return route.edit ? <EditHome/> : <NavPage title={t("shell.HomeCards")}><Scroll class="flex-1" contentClass="p-4"><HomePanel/></Scroll></NavPage>;
          case "navigation": return <NavigationMenu edit={route.edit} go={openMenuPage} customize={()=>nav.push({name:"navigation",edit:true})}/>;
          case "discover": return <WorkBrowser list={open => <DiscoverWorks open={open} source={route.source} homeCard={route.homeCard} query={route.query} collection={route.collection}
            subscribe={initial => nav.push({name:"subscriptions",initial})}
            article={(title, url) => nav.push({name:"article",title,url})}
            login={(resume) => nav.push({ name: "accounts", changed: (next) => { homeProfile.set(profileName(next)); resume(next); } })} />} />;
          case "subscriptions": return <Subscriptions initial={route.initial} />;
          case "queue": return <OrdinaryDownloads open={openLinkedItem} settings={() => nav.push({name:"download-settings"})} />;
          case "download-settings": return <QueueSettings />;
          case "article": return <Spotlight title={route.title} url={route.url} open={openLinkedItem} />;
          case "comments": return <Comments route={route.comment} open={openLinkedItem} thread={comment => nav.push({name:"comments",comment})} />;
          case "cache": return <CacheSettings />;
            case "blocked-users": return <BlockedArtists />;
          case "api-settings": return <ApiSettings />;
          case "settings-transfer": return <SettingsTransferPage />;
          case "links": return <LinkInput initial={route.input} open={openLinkedItem} />;
          case "linked-item": return <WorkDetail {...route} />;
          case "accounts": return <AccountSettings changed={route.changed} close={() => nav.pop()}
            showProfile={(uid) => nav.push({ name: "own-profile", uid })} />;
          case "own-profile": return <OwnProfile uid={route.uid} collection={collection => nav.push({name:"discover",collection})} />;
          case "artworks": return <ArtworkGallery mixed={route.mixed} readBook={readBook}
            play={(animation) => nav.push({ name: "animation", ...animation })}
            read={(selection) => nav.push({ name: "artwork", selection })} />;
          case "artwork": return <ArtworkReader {...route.selection} imageSearch={file=>nav.push({name:"image-search",file})} />;
          case "image-search": return <ReverseImageSearch file={route.file} shared={route.shared} open={openLinkedItem}/>;
          case "help": return <Help/>;
          case "about": return <About/>;
          case "downloads": return <DownloadedBooks read={readBook} />;
          case "pages": return <Pages {...route} />;
          case "online-reader": return <OnlinePageReader {...route} open={(uid, id) => OnlineArt.openPages(uid, id)} />;
          case "novel": return <NovelReader {...route} />;
          case "animation": return <AnimationReader title={route.title} frames={route.frames} durationMs={route.durationMs} />;
          case "reader": return <Reader {...route} />;
        }
      }}
    </NavStack>
    </View>
  </Window>
  );
});
