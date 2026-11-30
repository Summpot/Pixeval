import { searchError } from "./search-filters";
import { cleanup, computed, List, signal, Text, View } from "nsh";
import { Button, Input, MenuButton, NavPage } from "nsh/base";
import { Discovery, DiscoveryCover, HomeCards, MobileAccounts, PixivCollections, PixivSearch } from "pixeval/reader";
import { collectionTitle, type Collection } from "./collections";
import { type Accounts } from "./accounts";
import { type LinkTarget } from "./pixiv-links";
import { type SearchQuery } from "./search";
import { bookmarksChanged, onBookmarkChange, watchlist } from "./relations";
import { BulkWorks } from "./bulk-works";
import { selectable, workKey } from "./bulk-operation";
import { WorkGrid } from "./work-grid";
import { readerFlow, type ReaderFlow } from "./reader-flow";
import { WorkFilter, type AppliedFilter } from "./work-filter";
import { subscriptionFor, type SubscriptionSpec } from "./subscriptions";

import {cardName,type HomeCard} from "./home-cards";

type Options = Parameters<typeof Discovery.open>[1];
type Card = Awaited<ReturnType<typeof Discovery.next>>["items"][number];
const sources = [
  { id: "recommend", label: "推荐" }, { id: "ranking", label: "排行榜" }, { id: "new", label: "发现新作" },
  { id: "following", label: "关注新作" }, { id: "mypixiv", label: "好 P 友作品" },
  { id: "bookmarks", label: "我的收藏" },
];
const kinds = [{ id: "illust", label: "插画" }, { id: "manga", label: "漫画" }, { id: "novel", label: "小说" }];
const rankNames: Record<string, string> = {
  day: "日榜", week: "周榜", month: "月榜", day_male: "男性喜爱", day_female: "女性喜爱",
  day_manga: "漫画日榜", week_manga: "漫画周榜", month_manga: "漫画月榜", week_original: "原创周榜",
  week_rookie: "新人周榜", day_r18: "R-18 日榜", day_male_r18: "R-18 男性喜爱", day_female_r18: "R-18 女性喜爱",
  week_r18: "R-18 周榜", week_r18g: "R-18G 周榜", day_ai: "AI 日榜", day_r18_ai: "AI R-18 日榜",
  week_ai: "AI 周榜", week_ai_r18: "AI R-18 周榜",
};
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
  function pressItem(item: Card, ordered: Card[]) {
    if (item.kind === "spotlight") {
      if (item.article) props.article(item.title, item.article);
      else error.set("此特辑没有可打开的文章地址");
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
  const choices = () => grouped(options().source) ? [{ id: "illust", label: "插画与漫画" }, kinds[2]] : kinds;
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
      const saved = await Discovery.filterWorks(id);
      if (!current(version)) return;
      rules.set(saved); loaded.set(merged); end.set(result.exhausted);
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
  return <NavPage title={props.homeCard?cardName(props.homeCard.kind):spotlight ? "Pixiv 特辑" : props.collection ? collectionTitle(props.collection.source) : props.query ? "搜索结果" : "发现作品"}>
    <View class="flex-1 gap-2 p-3">
      <If when={!multi()}>
      <If when={spotlight}><MenuButton class="min-h-11 justify-center" accessibilityLabel={`特辑分类 · ${collectionTitle(category())}`}
        items={categories.map(source => ({id:source,label:collectionTitle(source),checked:source === category()}))}
        onSelect={({id}) => { const next = categories.find(source => source === id); if (next) { category.set(next); void restart(); } }}>
        <Text>{collectionTitle(category())}</Text></MenuButton></If>
      <If when={props.query}><Text>{props.query?.word}</Text></If>
      <If when={subscription && accounts()?.activeUid}><Button class="min-h-11" onPress={() => props.subscribe(subscription!)}><Text>订阅此来源</Text></Button></If>
      <If when={!props.homeCard && !props.query && !props.collection}><View class="flex-row gap-2">
        <MenuButton class="min-h-11 flex-1 justify-center" accessibilityLabel="作品来源"
          items={sources.map(item => ({ ...item, checked: item.id === options().source }))}
          onSelect={({ id }) => restart({ ...options(), source: id })}>
          <Text>{sources.find(item => item.id === options().source)!.label}</Text></MenuButton>
        <MenuButton class="min-h-11 flex-1 justify-center" accessibilityLabel="作品类型"
          items={choices().map(item => ({ ...item, checked: item.id === options().kind }))}
          onSelect={({ id }) => restart({ ...options(), kind: id })}>
          <Text>{choices().find(item => item.id === options().kind)?.label}</Text></MenuButton>
      </View></If>
      <If when={popular().length}>
        <Text class="font-semibold">热门预览</Text>
        <List horizontal each={popular()} keyExtractor={cardKey} estimatedItemSize={100} style={{ height: 96 }}>
          {(item) => <Button class="w-24 items-center" onPress={() => props.open({ kind: item().kind, id: item().id })}>
            <If when={item().cover}><View class="w-14 h-14"><DiscoveryCover url={item().cover!} /></View></If>
            <Text>{item().title}</Text></Button>}
        </List>
      </If>
      <If when={previewError()}><Button class="min-h-11" onPress={() => loadPreview(generation, accounts()!.activeUid!)}>
        <Text>{"重试热门预览 · " + previewError()}</Text></Button></If>
      <If when={options().source === "ranking"}>
        <MenuButton class="min-h-11 justify-center" accessibilityLabel={`榜单模式 · ${rankNames[options().rank] ?? options().rank}`}
          items={rankModes().map(id => ({ id, label: rankNames[id] ?? id, checked: id === options().rank }))}
          onSelect={({ id }) => restart({ ...options(), rank: id })}><Text>{rankNames[options().rank]}</Text></MenuButton>
        <If when={defaultRank() && options().rank !== defaultRank()}>
          <Button class="min-h-11 justify-center" onPress={saveDefaultRank}><Text>设为此类型默认榜单</Text></Button>
        </If>
        <View class="flex-row gap-2"><Input class="flex-1 min-h-11" testID="discovery-date" accessibilityLabel="榜单日期"
          placeholder={maxDate()} value={date()} onChange={({ value }) => date.set(value)} />
          <Button class="min-h-11 justify-center" onPress={() => restart({ ...options(), date: date().trim() })}><Text>应用日期</Text></Button></View>
      </If>
      <If when={options().source === "following"}>
        <MenuButton class="min-h-11 justify-center" accessibilityLabel="关注可见性"
          items={[{ id: "public", label: "公开关注", checked: !options().private }, { id: "private", label: "私密关注", checked: options().private }]}
          onSelect={({ id }) => restart({ ...options(), private: id === "private" })}>
          <Text>{options().private ? "私密关注" : "公开关注"}</Text></MenuButton>
      </If>
      <If when={options().source === "bookmarks"}>
        <View class="flex-row gap-2">
          <MenuButton class="min-h-11 flex-1 justify-center" accessibilityLabel={`收藏可见性 · ${options().private ? "私密" : "公开"}`}
            items={[{id:"public",label:"公开收藏",checked:!options().private},{id:"private",label:"私密收藏",checked:options().private}]}
            onSelect={({id}) => restart({...options(),private:id === "private"})}><Text>{options().private ? "私密收藏" : "公开收藏"}</Text></MenuButton>
          <MenuButton class="min-h-11 flex-1 justify-center" accessibilityLabel={`收藏标签 · ${options().bookmarkTag === "未分類" ? "未分类" : options().bookmarkTag || "全部标签"}`}
            items={[{id:"all",label:"全部标签",checked:!options().bookmarkTag},{id:"uncategorized",label:"未分类",checked:options().bookmarkTag === "未分類"},
              ...bookmarkTags().map(tag => ({id:"tag:"+tag,label:tag,checked:options().bookmarkTag === tag}))]}
            onSelect={({id}) => restart({...options(),bookmarkTag:id === "all" ? "" : id === "uncategorized" ? "未分類" : id.slice(4)})}>
            <Text>{options().bookmarkTag === "未分類" ? "未分类" : options().bookmarkTag || "全部标签"}</Text></MenuButton>
        </View>
        <If when={tagError() && accounts()?.activeUid}><Button class="min-h-11" onPress={() => loadTags(generation, accounts()!.activeUid!, options())}>
          <Text>{"重试收藏标签 · " + tagError()}</Text></Button></If>
      </If>
      </If>
      <If when={accounts() && !accounts()!.activeUid}>
        <Button class="min-h-11 justify-center" onPress={() => props.login(next => { void restart(options(), next); })}>
          <Text>{props.collection ? "登录以浏览此列表" : "登录以浏览作品"}</Text></Button>
      </If>
      <If when={error()}><Text>{error()}</Text></If>
      <If when={busy()}><Text>正在读取作品…</Text></If>
      <If when={!multi() && handle !== undefined && rules() && loaded().some(selectable)}>
        <If when={!editingFilter()}><Button class="min-h-11" disabled={busy()} onPress={() => editingFilter.set(true)}>
          <Text>{rules()!.hidden.length ? `作品筛选 · 已隐藏 ${rules()!.hidden.length}` : "作品筛选"}</Text></Button></If>
        <If when={editingFilter()}><WorkFilter handle={handle!} saved={rules()!} close={() => editingFilter.set(false)}
          applied={value => { rules.set(value); editingFilter.set(false); popular.set([]); if (accounts()?.activeUid) void loadPreview(generation, accounts()!.activeUid!); }} /></If>
      </If>
      <If when={!busy() && !error() && end() && !cards().length}><Text>{loaded().length ? "已加载的作品均被筛选隐藏" : props.collection ? "此列表暂无条目" : props.query ? "没有搜索结果" : options().source === "ranking" ? "该日期的榜单为空" : "暂无作品"}</Text></If>
      <If when={multi() && accounts()?.activeUid}><BulkWorks uid={accounts()!.activeUid!} items={cards()} selected={selected()}
        select={keys => selected.set(keys)} lock={value => selectionLocked.set(value)} exit={exitSelection} changed={bookmarksChanged} /></If>
      <If when={cards().length > 0}><WorkGrid items={cards()} press={pressItem} multi={multi()} selected={selected()} /></If>
      <If when={!multi() && !editingFilter() && (accounts()?.activeUid || error())}><View class="flex-row gap-2">
        <If when={cards().some(selectable)}><Button class="min-h-11 flex-1 justify-center" onPress={() => multi.set(true)}><Text>多选</Text></Button></If>
        <Button class="min-h-11 flex-1 justify-center" onPress={() => restart()}><Text>刷新</Text></Button>
        <If when={!end()}><Button class="min-h-11 flex-1 justify-center" disabled={busy()} onPress={more}>
          <Text>{error() ? "重试" : "下一页"}</Text></Button></If>
      </View></If>
    </View>
  </NavPage>;
}
