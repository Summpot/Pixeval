import { t } from "nsh/i18n";
import { searchError } from "./search-filters";
import { cleanup, computed, List, Scroll, signal, Text, View } from "nsh";
import { NavPage } from "nsh/base";
import { Discovery, DiscoveryCover, HomeCards, MobileAccounts, PixivCollections, PixivSearch } from "pixeval/reader";
import { collectionTitle, type Collection } from "./collections";
import { type Accounts } from "./accounts";
import { type LinkTarget } from "./pixiv-links";
import { type SearchQuery } from "./search";
import { bookmarksChanged, onBookmarkChange, onWorkBookmarkRead, watchlist, workFilterChanges } from "./relations";
import { BulkWorks } from "./bulk-works";
import { selectable, workKey } from "./bulk-operation";
import { createGridPreferences, GridMenuChip, WorkGrid, WorkGridOptions } from "./work-grid";
import { AppButton, IconButton } from "./ui/button";
import { Chip } from "./ui/chip";
import { EmptyState, ErrorBanner, NoticeBar, SegmentedControl } from "./ui/controls";
import { TextField } from "./ui/input";
import { BottomSheet } from "./ui/sheet";
import { readerFlow, type ReaderFlow } from "./reader-flow";
import { WorkFilter, type AppliedFilter } from "./work-filter";
import { subscriptionFor, type SubscriptionSpec } from "./subscriptions";

import {cardName,type HomeCard} from "./home-cards";

type Options = Parameters<typeof Discovery.open>[1];
type Card = Awaited<ReturnType<typeof Discovery.next>>["items"][number];
const sources = () => [
  { id: "recommend", label: t("navigation.WorkRecommended") }, { id: "ranking", label: t("navigation.WorkRanking") }, { id: "new", label: t("navigation.WorkNew") },
  { id: "following", label: t("navigation.WorkFollowing") }, { id: "mypixiv", label: t("navigation.WorkMyPixiv") },
  { id: "bookmarks", label: t("navigation.WorkBookmarks") },
];
const kinds = () => [{ id: "illust", label: t("search.Illustration") }, { id: "manga", label: t("search.Manga") }, { id: "novel", label: t("search.Novel") }];
const rankKeys: Record<string, Parameters<typeof t>[0]> = {
  day: "rank.Day", week: "rank.Week", month: "rank.Month", day_male: "rank.Men", day_female: "rank.Women",
  day_manga: "rank.MangaDay", week_manga: "rank.MangaWeek", month_manga: "rank.MangaMonth", week_original: "rank.Original",
  week_rookie: "rank.Rookie", day_r18: "rank.R18Day", day_male_r18: "rank.R18Men", day_female_r18: "rank.R18Women",
  week_r18: "rank.R18Week", week_r18g: "rank.R18GWeek", day_ai: "rank.AiDay", day_r18_ai: "rank.AiR18Day",
  week_ai: "rank.AiWeek", week_ai_r18: "rank.AiR18Week",
};
const rankName = (id: string) => rankKeys[id] ? t(rankKeys[id]) : id;
const initial: Options = { source: "recommend", kind: "illust", rank: "day", date: "", private: false, bookmarkTag: "" };
const cardKey = (item: Card) => item.kind + ":" + item.id;
const grouped = (source: string) => ["ranking", "following", "mypixiv", "bookmarks"].includes(source);

export function DiscoverWorks(props: { source?:string; homeCard?:HomeCard; query?: SearchQuery; collection?: Collection; subscribe: (spec:SubscriptionSpec) => void; article: (title: string, url: string) => void; open: (target: LinkTarget, flow?: ReaderFlow) => void; login: (changed: (next: Accounts) => void) => void }) {
  const subscription = subscriptionFor(props.collection);
  const spotlight = props.collection?.source.startsWith("spotlight-");
  const categories = ["spotlight-all", "spotlight-spotlight", "spotlight-tutorial", "spotlight-inspiration"] as const;
  const category = signal<Collection["source"]>("spotlight-all");
  const options = signal<Options>(initial);
  const accounts = signal<Accounts | null>(null);
  const loaded = signal<Card[]>([]);
  const rules = signal<AppliedFilter | null>(null), editingFilter = signal(false);
  const cards = computed(() => {
    const saved = rules();
    if (!saved) return [];
    const hidden = new Set(saved.hidden);
    return loaded().filter(card => !hidden.has(cardKey(card)));
  });
  const rankModes = signal<string[]>([]);
  const maxDate = signal("");
  const date = signal("");
  const busy = signal(false);
  const refreshing = signal(false), dateOpen = signal(false), stalled = signal(false);
  const grid = createGridPreferences();
  const error = signal("");
  const end = signal(false);
  const defaultRank = signal("");
  const multi = signal(false), selected = signal<string[]>([]), selectionLocked = signal(false);
  const bulkHeight = signal(0);
  let bookmarksDirty = false;
  const bookmarkTags = signal<string[]>([]), tagError = signal("");
  const popular = signal<Card[]>([]), previewError = signal("");
  let handle: number | undefined, generation = 0, active = true;
  let firstPage = true;
  function close() {
    if (handle !== undefined) { Discovery.close(handle); handle = undefined; }
  }
  cleanup(() => { active = false; ++generation; close(); });
  const unsubscribe = onBookmarkChange(() => {
    if (!active || options().source !== "bookmarks") return;
    if (multi()) bookmarksDirty = true;
    else void restart();
  });
  cleanup(unsubscribe);
  cleanup(onWorkBookmarkRead(({uid, target, active: bookmarked}) => {
    if (!active || uid !== accounts()?.activeUid) return;
    const matches = (item: Card) => item.kind === target.kind && item.id === target.id && item.bookmarked !== bookmarked;
    for (const list of [loaded, popular]) {
      const items = list();
      if (items.some(matches)) list.set(items.map(item => matches(item) ? {...item, bookmarked} : item));
    }
  }));
  cleanup(watchlist.subscribe(() => {
    if (active && props.collection?.source.startsWith("watching-")) void restart();
  }));
  const current = (version: number) => active && version === generation;
  let ruleRevision = 0;
  async function readRules(version: number, id: number) {
    while (current(version)) {
      const revision = ruleRevision;
      const saved = await Discovery.filterWorks(id);
      if (!current(version)) return;
      if (revision === ruleRevision) {
        rules.set(saved);
        if (!selectionLocked() && selected().length) {
          const hidden = new Set(saved.hidden);
          selected.set(selected().filter(key => !hidden.has(key)));
        }
        return;
      }
    }
  }
  cleanup(workFilterChanges.subscribe(() => {
    if (!active || handle === undefined) return;
    ++ruleRevision;
    const version = generation;
    void readRules(version, handle).catch(reason => {
      if (current(version)) { rules.set(null); failed(version, reason); }
    });
    editingFilter.set(false); popular.set([]);
    const owner = accounts()?.activeUid;
    if (owner) void loadPreview(version, owner);
  }));
  function pressItem(item: Card, ordered: Card[]) {
    if (item.kind === "spotlight") {
      if (item.article) props.article(item.title, item.article);
      else error.set(t("discovery.MissingArticle"));
      return;
    }
    if (!multi()) {
      props.open({kind:item.kind,id:item.id}, readerFlow(accounts()?.activeUid ?? undefined, item, ordered));
      return;
    }
    if (selectionLocked() || !selectable(item)) return;
    const key = workKey(item);
    selected.set(selected().includes(key) ? selected().filter(old => old !== key) : [...selected(), key]);
  }
  function exitSelection() {
    multi.set(false); selected.set([]); selectionLocked.set(false);
    if (bookmarksDirty) { bookmarksDirty = false; void restart(); }
  }
  const choices = () => grouped(options().source) ? [{ id: "illust", label: t("home.ArtManga") }, kinds()[2]] : kinds();
  function failed(version: number, failure: unknown) {
    if (current(version)) error.set(searchError(failure));
  }
  let previewRevision = 0;
  async function loadPreview(version: number, uid: string) {
    const attempt = ++previewRevision;
    const query = props.query;
    if (!query || query.kind === "user") return;
    previewError.set("");
    try {
      const items = await PixivSearch.popular(uid, query.kind, query.word, query.filters);
      if (current(version) && attempt === previewRevision) popular.set(items);
    } catch (failure) { if (current(version) && attempt === previewRevision) previewError.set(searchError(failure)); }
  }
  async function loadTags(version: number, uid: string, options: Options) {
    tagError.set(""); bookmarkTags.set([]);
    try {
      const tags = await Discovery.bookmarkTags(uid, options.kind, options.private);
      if (current(version)) bookmarkTags.set([...new Set(tags)]);
    } catch (e) { if (current(version)) tagError.set(String(e)); }
  }
  async function page(version: number, id: number, uid: string) {
    const skippedPages = new Set<string>();
    while (current(version)) {
      const result = await Discovery.next(uid, id);
      if (!current(version)) return;
      const replace = firstPage;
      const seen = new Set(replace ? [] : loaded().map(cardKey));
      const fresh = result.items.filter(item => {
        const key = cardKey(item);
        if (seen.has(key)) return false;
        seen.add(key);
        return true;
      });
      firstPage = false;
      const merged = () => replace ? fresh : [...loaded(), ...fresh];
      try {
        await readRules(version, id);
      } catch (reason) {
        if (current(version)) { rules.set(null); loaded.set(merged()); }
        throw reason;
      }
      if (!current(version)) return;
      loaded.set(merged());
      end.set(result.exhausted);
      const hidden = new Set(rules()?.hidden);
      if (result.exhausted || fresh.some(item => !hidden.has(cardKey(item)))) return;
      // Empty, filtered and duplicate-only pages may still lead to new work.
      // Stop a repeating response before it can request the same page forever.
      const signature = result.items.map(cardKey).join(",");
      if (skippedPages.has(signature)) { stalled.set(true); return; }
      skippedPages.add(signature);
    }
  }
  async function restart(next: Options = options(), nextAccount?: Accounts, refresh = false) {
    const version = ++generation;
    multi.set(false); selected.set([]); selectionLocked.set(false); bookmarksDirty = false;
    const useDefault = !!nextAccount || next.source !== options().source || next.kind !== options().kind;
    if (next.source !== options().source) next = { ...next, private: false };
    if (useDefault || next.private !== options().private) next = { ...next, bookmarkTag: "" };
    if (grouped(next.source) && next.kind === "manga") next = { ...next, kind: "illust" };
    close(); firstPage = true; options.set(next); editingFilter.set(false); dateOpen.set(false);
    if (!refresh) { loaded.set([]); rules.set(null); popular.set([]); }
    refreshing.set(refresh); stalled.set(false); busy.set(true); previewError.set(""); error.set(""); end.set(false);
    try {
      const list = nextAccount ?? await MobileAccounts.list();
      if (!current(version)) return;
      if (list.activeUid !== accounts()?.activeUid) { loaded.set([]); rules.set(null); popular.set([]); }
      accounts.set(list);
      if (next.source === "ranking") {
        const [modes, maximum, preferred] = await Promise.all([Discovery.rankModes(next.kind), Discovery.maxDate(), Discovery.defaultRank(next.kind)]);
        if (!current(version)) return;
        rankModes.set(modes); maxDate.set(maximum); defaultRank.set(preferred);
        if (useDefault || !modes.includes(next.rank)) { next = { ...next, rank: preferred }; options.set(next); }
      }
      if (!list.activeUid) return;
      if (next.source === "bookmarks") void loadTags(version, list.activeUid, next);
      const opened = props.homeCard ? await HomeCards.open(list.activeUid,props.homeCard) : props.collection ? await PixivCollections.open(list.activeUid, spotlight ? category() : props.collection.source, props.collection.id) :
        props.query ? await PixivSearch.open(list.activeUid, props.query.kind, props.query.word, props.query.filters) : await Discovery.open(list.activeUid, next);
      if (!current(version)) { Discovery.close(opened); return; }
      handle = opened;
      void loadPreview(version, list.activeUid);
      await page(version, opened, list.activeUid);
    } catch (failure) { failed(version, failure); }
    finally { if (current(version)) { busy.set(false); refreshing.set(false); } }
  }
  async function more() {
    if (busy() || end() || multi()) return;
    const id = handle, uid = accounts()?.activeUid, version = generation;
    if (id === undefined || !uid) { void restart(); return; }
    busy.set(true); stalled.set(false); error.set("");
    try { await page(version, id, uid); }
    catch (failure) { failed(version, failure); }
    finally { if (current(version)) busy.set(false); }
  }
  function refresh() {
    if (!busy() && !multi()) void restart(options(), undefined, true);
  }
  async function saveDefaultRank() {
    const version = generation, { kind, rank } = options();
    try {
      await Discovery.saveDefaultRank(kind, rank);
      if (current(version)) defaultRank.set(rank);
    } catch (failure) { failed(version, failure); }
  }
  const baseFeed = !props.homeCard && !props.query && !props.collection;
  const title = () => props.homeCard ? cardName(props.homeCard.kind) : spotlight ? t("discovery.Spotlight")
    : props.collection ? collectionTitle(props.collection.source) : props.query ? props.query.word : t("shell.Discover");
  const sourceLabel = () => sources().find(item => item.id === options().source)?.label ?? "";
  const tagLabel = () => options().bookmarkTag === "未分類" ? t("discovery.Untagged") : options().bookmarkTag || t("discovery.AllTags");
  const filterLabel = () => rules()?.hidden.length ? t("discovery.HiddenCount", { count: rules()!.hidden.length }) : t("discovery.Filter");
  const emptyLabel = () => loaded().length ? t("discovery.AllHidden") : props.collection ? t("discovery.EmptyList")
    : props.query ? t("discovery.EmptySearch") : options().source === "ranking" ? t("discovery.EmptyRank") : t("discovery.EmptyWorks");
  const signInLabel = () => props.collection ? t("discovery.SignInList") : t("discovery.SignInWorks");
  const canAppend = () => !!accounts()?.activeUid && !busy() && !end() && !error() && !stalled() && !multi() && !editingFilter();
  function HeaderActions() {
    return <View class="flex-row items-center">
      <If when={!multi() && cards().some(selectable)}><IconButton testID="discover-select" icon="check-circle"
        accessibilityLabel={t("discovery.Select")} onPress={() => multi.set(true)}/></If>
      <If when={!multi() && accounts()?.activeUid}><IconButton testID="discover-refresh" icon="refresh" disabled={busy()}
        accessibilityLabel={t("discovery.Refresh")} onPress={refresh}/></If>
      <If when={!multi() && rules() && loaded().some(selectable)}><IconButton testID="discover-filter" icon="filter" disabled={busy()}
        accessibilityLabel={filterLabel()} onPress={() => editingFilter.set(true)}/></If>
    </View>;
  }
  void restart({...initial,source:props.source??initial.source});
  return <NavPage title={title()} headerRight={<HeaderActions/>}
    header={<View class="min-h-11 flex-row items-center gap-2 bg-background px-3">
      <Text class="flex-1 text-lg font-semibold text-foreground">{title()}</Text><HeaderActions/></View>}>
    <View testID="discover-page" class="flex-1 gap-2 bg-background px-3 pt-2">
      <If when={!multi()}>
        <If when={baseFeed}><SegmentedControl value={options().kind} accessibilityLabel={t("home.WorkType")}
          options={choices().map(item => ({ value:item.id, label:item.label, testID:"discover-type-" + item.id }))}
          onChange={kind => void restart({...options(), kind})}/></If>
        <If when={baseFeed || spotlight || subscription || cards().length}>
          <Scroll horizontal testID="discover-options" scrollbar={false} style={{height: 48, flexShrink: 0}}
            contentClass="flex-row items-center gap-2">
            <If when={baseFeed}><GridMenuChip testID="discover-source" label={t("discovery.Source")} value={sourceLabel()}
              accessibilityLabel={t("discovery.Source")} items={sources().map(item=>({...item,checked:item.id===options().source}))}
              onSelect={source=>void restart({...options(),source})}/></If>
            <If when={spotlight}><GridMenuChip label={t("discovery.Category")} value={collectionTitle(category())}
              items={categories.map(id=>({id,label:collectionTitle(id),checked:id===category()}))}
              onSelect={id=>{ const next=categories.find(source=>source===id); if(next){category.set(next);void restart();} }}/></If>
            <If when={options().source === "ranking"}>
              <GridMenuChip testID="discover-rank" label={t("discovery.RankMode")} value={rankName(options().rank)}
                items={rankModes().map(id=>({id,label:rankName(id),checked:id===options().rank}))}
                onSelect={rank=>void restart({...options(),rank})}/>
              <Chip testID="discover-date" label={options().date || t("discovery.RankDate")} onPress={()=>{date.set(options().date);dateOpen.set(true);}}/>
              <If when={defaultRank() && options().rank !== defaultRank()}><Chip label={t("discovery.SaveRank")} onPress={saveDefaultRank}/></If>
            </If>
            <If when={options().source === "following"}>
              <GridMenuChip label={t("discovery.FollowingVisibility")} accessibilityLabel={t("discovery.FollowingVisibility")}
                value={options().private ? t("discovery.PrivateFollowing") : t("discovery.PublicFollowing")}
                items={[{id:"public",label:t("discovery.PublicFollowing"),checked:!options().private},{id:"private",label:t("discovery.PrivateFollowing"),checked:options().private}]}
                onSelect={id=>void restart({...options(),private:id==="private"})}/>
            </If>
            <If when={options().source === "bookmarks"}>
              <GridMenuChip label={t("discovery.BookmarkVisibility")}
                accessibilityLabel={t("discovery.BookmarkVisibility") + " · " + (options().private ? t("home.Private") : t("home.Public"))}
                value={options().private ? t("discovery.PrivateBookmarks") : t("discovery.PublicBookmarks")}
                items={[{id:"public",label:t("discovery.PublicBookmarks"),checked:!options().private},{id:"private",label:t("discovery.PrivateBookmarks"),checked:options().private}]}
                onSelect={id=>void restart({...options(),private:id==="private"})}/>
              <GridMenuChip label={t("home.BookmarkTag")} value={tagLabel()}
                items={[{id:"all",label:t("discovery.AllTags"),checked:!options().bookmarkTag},{id:"uncategorized",label:t("discovery.Untagged"),checked:options().bookmarkTag==="未分類"},
                  ...bookmarkTags().map(tag=>({id:"tag:"+tag,label:tag,checked:options().bookmarkTag===tag}))]}
                onSelect={id=>void restart({...options(),bookmarkTag:id==="all"?"":id==="uncategorized"?"未分類":id.slice(4)})}/>
            </If>
            <If when={cards().length}><WorkGridOptions preferences={grid} sortable={cards().some(selectable)}/></If>
            <If when={subscription && accounts()?.activeUid}><Chip icon="plus" label={t("discovery.Subscribe")} onPress={()=>props.subscribe(subscription!)}/></If>
          </Scroll>
        </If>
        <If when={popular().length}>
          <Text class="font-semibold text-foreground">{t("discovery.Popular")}</Text>
          <List horizontal each={popular()} keyExtractor={cardKey} estimatedItemSize={100} style={{height:96}}>
            {item=><AppButton class="w-24" variant="ghost" accessibilityLabel={item().title} onPress={()=>props.open({kind:item().kind,id:item().id})}>
              <View class="items-center gap-1"><If when={item().cover}><View class="h-12 w-16 overflow-hidden rounded-lg bg-muted"><DiscoveryCover url={item().cover!}/></View></If>
                <Text class="truncate text-sm text-foreground">{item().title}</Text></View></AppButton>}
          </List>
        </If>
        <If when={previewError() && accounts()?.activeUid}>
          <ErrorBanner message={previewError()} action={<AppButton variant="ghost" label={t("discovery.RetryPopular")} onPress={()=>loadPreview(generation, accounts()!.activeUid!)}/>}/>
        </If>
        <If when={options().source === "bookmarks" && tagError() && accounts()?.activeUid}>
          <ErrorBanner message={tagError()} action={<AppButton variant="ghost" label={t("discovery.RetryTags")} onPress={()=>loadTags(generation, accounts()!.activeUid!, options())}/>}/>
        </If>
      </If>
      <If when={accounts() && !accounts()!.activeUid}>
        <EmptyState icon="user" title={t("shell.Guest")} action={<AppButton testID="discovery-login" label={signInLabel()}
          onPress={()=>props.login(next=>void restart(options(),next))}/>}/>
      </If>
      <If when={!busy() && !error() && end() && !cards().length}><EmptyState icon="image" title={emptyLabel()}/></If>
      <If when={cards().length}><WorkGrid preferences={grid} items={cards()} press={pressItem} multi={multi()} selected={selected()}
        onEndReached={canAppend() ? more : undefined}
        onRefresh={!multi() && (!busy() || refreshing()) ? refresh : undefined} refreshing={refreshing()}/></If>
      <If when={busy() && !refreshing()}><Text testID="discover-loading" accessibilityLiveRegion="polite" class="py-1 text-center text-sm text-muted-foreground">{t("discovery.Loading")}</Text></If>
      <If when={error()}><ErrorBanner testID="discover-error" message={error()} action={<AppButton testID="discover-retry"
        variant="ghost" label={t("shell.Retry")} onPress={()=>end() ? refresh() : more()}/>}/></If>
      <If when={stalled() && !busy() && !end() && !error()}><NoticeBar message={t("discovery.RepeatedPage")}
        action={<AppButton testID="discover-continue" variant="ghost" label={t("shell.Retry")} onPress={more}/>}/></If>
      <If when={multi() && accounts()?.activeUid}>
        <View style={{height:bulkHeight(),flexShrink:0}}/>
        <View class="absolute bottom-0 left-3 right-3" onLayout={({bounds})=>bulkHeight.set(bounds.size.height)}>
          <BulkWorks uid={accounts()!.activeUid!} items={cards()} selected={selected()}
            select={keys=>selected.set(keys)} lock={value=>selectionLocked.set(value)} exit={exitSelection} changed={bookmarksChanged}/>
        </View>
      </If>
      <If when={editingFilter() && handle !== undefined && rules()}><WorkFilter handle={handle!} saved={rules()!} close={()=>editingFilter.set(false)}/></If>
      <BottomSheet open={dateOpen()} title={t("discovery.RankDate")} onOpenChange={dateOpen.set}>
        <TextField testID="discovery-date" label={t("discovery.RankDate")} placeholder={maxDate()} value={date()} onChange={({value})=>date.set(value)}/>
        <AppButton label={t("discovery.ApplyDate")} onPress={()=>{dateOpen.set(false);void restart({...options(),date:date().trim()});}}/>
      </BottomSheet>
    </View>
  </NavPage>;
}
