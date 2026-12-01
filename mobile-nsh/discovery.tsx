import { t } from "nsh/i18n";
import { searchError } from "./search-filters";
import { cleanup, computed, List, signal, Text, View } from "nsh";
import { Button, Input, MenuButton, NavPage } from "nsh/base";
import { Discovery, DiscoveryCover, HomeCards, MobileAccounts, PixivCollections, PixivSearch } from "pixeval/reader";
import { collectionTitle, type Collection } from "./collections";
import { type Accounts } from "./accounts";
import { type LinkTarget } from "./pixiv-links";
import { type SearchQuery } from "./search";
import { bookmarksChanged, onBookmarkChange, watchlist, workFilterChanges } from "./relations";
import { BulkWorks } from "./bulk-works";
import { selectable, workKey } from "./bulk-operation";
import { WorkGrid } from "./work-grid";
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
  const error = signal("");
  const end = signal(false);
  const defaultRank = signal("");
  const multi = signal(false), selected = signal<string[]>([]), selectionLocked = signal(false);
  let bookmarksDirty = false;
  const bookmarkTags = signal<string[]>([]), tagError = signal("");
  const popular = signal<Card[]>([]), previewError = signal("");
  let handle: number | undefined, generation = 0, active = true;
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
    const result = await Discovery.next(uid, id);
    if (!current(version)) return;
    const seen = new Set(loaded().map(cardKey));
    const fresh = result.items.filter(item => {
      const key = cardKey(item);
      if (seen.has(key)) return false;
      seen.add(key); return true;
    });
    const merged = [...loaded(), ...fresh];
    try {
      await readRules(version, id);
      if (!current(version)) return;
      loaded.set(merged); end.set(result.exhausted);
    } catch (reason) {
      if (current(version)) { rules.set(null); loaded.set(merged); }
      throw reason;
    }
  }
  async function restart(next: Options = options(), nextAccount?: Accounts) {
    const version = ++generation;
    multi.set(false); selected.set([]); selectionLocked.set(false); bookmarksDirty = false;
    const useDefault = !!nextAccount || next.source !== options().source || next.kind !== options().kind;
    if (next.source !== options().source) next = { ...next, private: false };
    if (useDefault || next.private !== options().private) next = { ...next, bookmarkTag: "" };
    if (grouped(next.source) && next.kind === "manga") next = { ...next, kind: "illust" };
    close(); options.set(next); loaded.set([]); rules.set(null); editingFilter.set(false); popular.set([]); previewError.set(""); error.set(""); busy.set(true); end.set(false);
    try {
      const list = nextAccount ?? await MobileAccounts.list();
      if (!current(version)) return;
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
    finally { if (current(version)) busy.set(false); }
  }
  async function more() {
    if (busy()) return;
    const id = handle, uid = accounts()?.activeUid, version = generation;
    if (id === undefined || !uid) { void restart(); return; }
    busy.set(true); error.set("");
    try { await page(version, id, uid); }
    catch (failure) { failed(version, failure); }
    finally { if (current(version)) busy.set(false); }
  }
  async function saveDefaultRank() {
    const version = generation, { kind, rank } = options();
    try {
      await Discovery.saveDefaultRank(kind, rank);
      if (current(version)) defaultRank.set(rank);
    } catch (failure) { failed(version, failure); }
  }
  void restart({...initial,source:props.source??initial.source});
  return <NavPage title={props.homeCard?cardName(props.homeCard.kind):spotlight ? t("discovery.Spotlight") : props.collection ? collectionTitle(props.collection.source) : props.query ? t("discovery.Results") : t("shell.Discover")}>
    <View class="flex-1 gap-2 p-3">
      <If when={!multi()}>
      <If when={spotlight}><MenuButton class="min-h-11 justify-center" accessibilityLabel={`${t("discovery.Category")} · ${collectionTitle(category())}`}
        items={categories.map(source => ({id:source,label:collectionTitle(source),checked:source === category()}))}
        onSelect={({id}) => { const next = categories.find(source => source === id); if (next) { category.set(next); void restart(); } }}>
        <Text>{collectionTitle(category())}</Text></MenuButton></If>
      <If when={props.query}><Text>{props.query?.word}</Text></If>
      <If when={subscription && accounts()?.activeUid}><Button class="min-h-11" onPress={() => props.subscribe(subscription!)}><Text>{t("discovery.Subscribe")}</Text></Button></If>
      <If when={!props.homeCard && !props.query && !props.collection}><View class="flex-row gap-2">
        <MenuButton class="min-h-11 flex-1 justify-center" accessibilityLabel={t("discovery.Source")}
          items={sources().map(item => ({ ...item, checked: item.id === options().source }))}
          onSelect={({ id }) => restart({ ...options(), source: id })}>
          <Text>{sources().find(item => item.id === options().source)!.label}</Text></MenuButton>
        <MenuButton class="min-h-11 flex-1 justify-center" accessibilityLabel={t("home.WorkType")}
          items={choices().map(item => ({ ...item, checked: item.id === options().kind }))}
          onSelect={({ id }) => restart({ ...options(), kind: id })}>
          <Text>{choices().find(item => item.id === options().kind)?.label}</Text></MenuButton>
      </View></If>
      <If when={popular().length}>
        <Text class="font-semibold">{t("discovery.Popular")}</Text>
        <List horizontal each={popular()} keyExtractor={cardKey} estimatedItemSize={100} style={{ height: 96 }}>
          {(item) => <Button class="w-24 items-center" onPress={() => props.open({ kind: item().kind, id: item().id })}>
            <If when={item().cover}><View class="w-14 h-14"><DiscoveryCover url={item().cover!} /></View></If>
            <Text>{item().title}</Text></Button>}
        </List>
      </If>
      <If when={previewError()}><Button class="min-h-11" onPress={() => loadPreview(generation, accounts()!.activeUid!)}>
        <Text>{t("discovery.RetryPopular") + " · " + previewError()}</Text></Button></If>
      <If when={options().source === "ranking"}>
        <MenuButton class="min-h-11 justify-center" accessibilityLabel={`${t("discovery.RankMode")} · ${rankName(options().rank)}`}
          items={rankModes().map(id => ({ id, label: rankName(id), checked: id === options().rank }))}
          onSelect={({ id }) => restart({ ...options(), rank: id })}><Text>{rankName(options().rank)}</Text></MenuButton>
        <If when={defaultRank() && options().rank !== defaultRank()}>
          <Button class="min-h-11 justify-center" onPress={saveDefaultRank}><Text>{t("discovery.SaveRank")}</Text></Button>
        </If>
        <View class="flex-row gap-2"><Input class="flex-1 min-h-11" testID="discovery-date" accessibilityLabel={t("discovery.RankDate")}
          placeholder={maxDate()} value={date()} onChange={({ value }) => date.set(value)} />
          <Button class="min-h-11 justify-center" onPress={() => restart({ ...options(), date: date().trim() })}><Text>{t("discovery.ApplyDate")}</Text></Button></View>
      </If>
      <If when={options().source === "following"}>
        <MenuButton class="min-h-11 justify-center" accessibilityLabel={t("discovery.FollowingVisibility")}
          items={[{ id: "public", label: t("discovery.PublicFollowing"), checked: !options().private }, { id: "private", label: t("discovery.PrivateFollowing"), checked: options().private }]}
          onSelect={({ id }) => restart({ ...options(), private: id === "private" })}>
          <Text>{options().private ? t("discovery.PrivateFollowing") : t("discovery.PublicFollowing")}</Text></MenuButton>
      </If>
      <If when={options().source === "bookmarks"}>
        <View class="flex-row gap-2">
          <MenuButton class="min-h-11 flex-1 justify-center" accessibilityLabel={`${t("discovery.BookmarkVisibility")} · ${options().private ? t("home.Private") : t("home.Public")}`}
            items={[{id:"public",label:t("discovery.PublicBookmarks"),checked:!options().private},{id:"private",label:t("discovery.PrivateBookmarks"),checked:options().private}]}
            onSelect={({id}) => restart({...options(),private:id === "private"})}><Text>{options().private ? t("discovery.PrivateBookmarks") : t("discovery.PublicBookmarks")}</Text></MenuButton>
          <MenuButton class="min-h-11 flex-1 justify-center" accessibilityLabel={`${t("home.BookmarkTag")} · ${options().bookmarkTag === "未分類" ? t("discovery.Untagged") : options().bookmarkTag || t("discovery.AllTags")}`}
            items={[{id:"all",label:t("discovery.AllTags"),checked:!options().bookmarkTag},{id:"uncategorized",label:t("discovery.Untagged"),checked:options().bookmarkTag === "未分類"},
              ...bookmarkTags().map(tag => ({id:"tag:"+tag,label:tag,checked:options().bookmarkTag === tag}))]}
            onSelect={({id}) => restart({...options(),bookmarkTag:id === "all" ? "" : id === "uncategorized" ? "未分類" : id.slice(4)})}>
            <Text>{options().bookmarkTag === "未分類" ? t("discovery.Untagged") : options().bookmarkTag || t("discovery.AllTags")}</Text></MenuButton>
        </View>
        <If when={tagError() && accounts()?.activeUid}><Button class="min-h-11" onPress={() => loadTags(generation, accounts()!.activeUid!, options())}>
          <Text>{t("discovery.RetryTags") + " · " + tagError()}</Text></Button></If>
      </If>
      </If>
      <If when={accounts() && !accounts()!.activeUid}>
        <Button testID="discovery-login" class="min-h-11 justify-center"
          accessibilityLabel={props.collection ? t("discovery.SignInList") : t("discovery.SignInWorks")}
          onPress={() => props.login(next => { void restart(options(), next); })}>
          <Text>{props.collection ? t("discovery.SignInList") : t("discovery.SignInWorks")}</Text></Button>
      </If>
      <If when={error()}><Text>{error()}</Text></If>
      <If when={busy()}><Text>{t("discovery.Loading")}</Text></If>
      <If when={!multi() && handle !== undefined && rules() && loaded().some(selectable)}>
        <If when={!editingFilter()}><Button class="min-h-11" disabled={busy()} onPress={() => editingFilter.set(true)}>
          <Text>{rules()!.hidden.length ? t("discovery.HiddenCount", { count: rules()!.hidden.length }) : t("discovery.Filter")}</Text></Button></If>
        <If when={editingFilter()}><WorkFilter handle={handle!} saved={rules()!} close={() => editingFilter.set(false)} /></If>
      </If>
      <If when={!busy() && !error() && end() && !cards().length}><Text>{loaded().length ? t("discovery.AllHidden") : props.collection ? t("discovery.EmptyList") : props.query ? t("discovery.EmptySearch") : options().source === "ranking" ? t("discovery.EmptyRank") : t("discovery.EmptyWorks")}</Text></If>
      <If when={multi() && accounts()?.activeUid}><BulkWorks uid={accounts()!.activeUid!} items={cards()} selected={selected()}
        select={keys => selected.set(keys)} lock={value => selectionLocked.set(value)} exit={exitSelection} changed={bookmarksChanged} /></If>
      <If when={cards().length > 0}><WorkGrid items={cards()} press={pressItem} multi={multi()} selected={selected()} /></If>
      <If when={!multi() && !editingFilter() && (accounts()?.activeUid || error())}><View class="flex-row gap-2">
        <If when={cards().some(selectable)}><Button class="min-h-11 flex-1 justify-center" onPress={() => multi.set(true)}><Text>{t("discovery.Select")}</Text></Button></If>
        <Button class="min-h-11 flex-1 justify-center" onPress={() => restart()}><Text>{t("discovery.Refresh")}</Text></Button>
        <If when={!end()}><Button class="min-h-11 flex-1 justify-center" disabled={busy()} onPress={more}>
          <Text>{error() ? t("shell.Retry") : t("discovery.Next")}</Text></Button></If>
      </View></If>
    </View>
  </NavPage>;
}
