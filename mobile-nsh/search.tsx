import { t } from "nsh/i18n";
import { cleanup, Clipboard, Scroll, signal, Text, token, View } from "nsh";
import { MenuButton, NavPage } from "nsh/base";
import { DiscoveryCover, MobileAccounts, PixivLinks, PixivSearch } from "pixeval/reader";
import { type Accounts } from "./accounts";
import { type LinkTarget } from "./pixiv-links";
import { SearchFilterForm, defaults, searchError, type Filters, type SearchChoices } from "./search-filters";

import { AppButton } from "./ui/button";
import { Chip } from "./ui/chip";
import { EmptyState, ErrorBanner, NoticeBar, SegmentedControl, Skeleton } from "./ui/controls";
import { Icon } from "./ui/icon";
import { SearchBar } from "./ui/input";
import { ListRow, SectionHeader } from "./ui/surface";

export type SearchQuery = { kind: string; word: string; filters: Filters };
type Local = Awaited<ReturnType<typeof PixivSearch.local>>;
type Tag = Awaited<ReturnType<typeof PixivSearch.suggest>>[number];
const kinds = () => [{ id: "illust", label: t("search.Artwork") }, { id: "novel", label: t("search.Novel") }, { id: "user", label: t("search.User") }];
const label = (kind: string) => kinds().find(item => item.id === kind)?.label ?? "";

export function SearchInput(props: {
  open: (target: LinkTarget) => void; results: (query: SearchQuery) => void;
  login: (changed: (next: Accounts) => void) => void;
}) {
  const input = signal(""), kind = signal("illust"), status = signal(""), busy = signal(false);
  const local = signal<Local | null>(null), uid = signal("");
  const suggestions = signal<Tag[]>([]), trending = signal<Tag[]>([]), trendKind = signal("illust");
  const trendsLoading = signal(false), trendsError = signal("");
  const art = signal<Filters>({ ...defaults }), novel = signal<Filters>({ ...defaults });
  const choices = signal<SearchChoices | null>(null);
  const activeFilters = () => kind() === "novel" ? novel() : art();
  function setFilters(value: Filters) {
    if (kind() === "novel") novel.set(value);
    else art.set(value);
  }
  let active = true, hints = 0, trends = 0, timer = 0, locals = 0, sessions = 0;
  cleanup(() => { active = false; clearTimeout(timer); });
  const failure = (e: unknown) => { if (active) status.set(searchError(e)); };
  async function readLocal(first = false) {
    const rev = ++locals;
    const value = await PixivSearch.local(input().trim());
    if (!active || rev !== locals) return;
    local.set(value);
    if (first) kind.set(value.defaultType);
  }
  async function load(account?: Accounts) {
    const rev = ++sessions;
    ++hints; ++trends; clearTimeout(timer);
    local.set(null); uid.set(""); suggestions.set([]); trending.set([]); choices.set(null); status.set("");
    art.set({ ...defaults }); novel.set({ ...defaults });
    try {
      await readLocal(true);
      const auth = account ?? await MobileAccounts.list();
      if (!active || rev !== sessions) return;
      uid.set(auth.activeUid ?? "");
      if (uid()) void loadTrends(trendKind());
    } catch (e) { if (rev === sessions) failure(e); }
  }
  async function loadChoices() {
    const rev = sessions, owner = uid();
    if (!owner || choices()) return;
    try {
      const next = await PixivSearch.choices(owner);
      if (active && rev === sessions) choices.set(next);
    } catch (e) { if (rev === sessions) failure(e); }
  }
  async function loadTrends(type: string) {
    const rev = ++trends;
    trendKind.set(type); trending.set([]); trendsLoading.set(true); trendsError.set("");
    try {
      const tags = await PixivSearch.trending(uid(), type);
      if (active && rev === trends) trending.set(tags);
    } catch (e) {
      if (active && rev === trends) trendsError.set(searchError(e));
    } finally {
      if (active && rev === trends) trendsLoading.set(false);
    }
  }
  function change(text: string) {
    input.set(text); status.set(""); suggestions.set([]);
    clearTimeout(timer);
    const rev = ++hints;
    timer = setTimeout(async () => {
      if (!active || rev !== hints) return;
      try {
        await readLocal();
        if (!active || rev !== hints || !uid() || !text.trim()) return;
        const result = await PixivSearch.suggest(uid(), text.trim());
        if (active && rev === hints) suggestions.set(result);
      } catch (e) { if (rev === hints) failure(e); }
    }, 300);
  }
  async function submit(text: string, direct = false) {
    const word = text.trim(), selected = kind();
    if (!word || busy()) return;
    busy.set(true); status.set("");
    try {
      const selectedFilters = { ...activeFilters() };
      const target = direct ? await PixivLinks.parse("pixeval://" + selected + "/" + word) : null;
      if (!direct) await PixivSearch.validate(uid() || null, selected, selectedFilters);
      await PixivSearch.remember(word, new Date().toISOString());
      await readLocal();
      if (active) {
        if (target) props.open(target);
        else props.results({ kind: selected, word, filters: selectedFilters });
      }
    } catch (e) { failure(e); }
    finally { if (active) busy.set(false); }
  }
  async function edit(action: string, word: string) {
    try {
      if (action === "copy") {
        const result = await Clipboard.writeText(word);
        if (active) status.set(result === "written" ? t("search.Copied") : result === "requested" ? t("search.CopyRequested") : t("search.CopyFailed"));
      } else {
        if (action === "delete") await PixivSearch.forget(word);
        else await PixivSearch.pin(word, action === "pin");
        await readLocal();
      }
    } catch (e) { failure(e); }
  }
  async function saveType() {
    try {
      await PixivSearch.setDefault(kind()); await readLocal();
      if (active) status.set(t("search.DefaultSaved"));
    }
    catch (e) { failure(e); }
  }
  function tagCard(tag: () => Tag, index: () => number) {
    const title = () => [tag().name, tag().translation].filter(Boolean).join(" · ");
    return <View style={{ width: "50%", paddingRight: index() % 2 ? 0 : 4, paddingLeft: index() % 2 ? 4 : 0 }}>
      <AppButton variant="ghost" class="overflow-hidden rounded-xl bg-muted" style={{padding: 0}} testID={"search-trend-" + index()}
        accessibilityLabel={title()} onPress={() => { kind.set(trendKind()); void submit(tag().name); }}>
        <View class="h-32 w-full items-center justify-center" testID={"search-trend-cover-" + index()}>
          <If when={tag().cover} else={<Icon name="image" size={28} color={token("muted-foreground")}/>}>
            <DiscoveryCover url={tag().cover!}/>
          </If>
        </View>
        <View class="absolute inset-0 justify-end gap-1 p-2" style={{
          backgroundImage: "linear-gradient(180deg, rgba(0,0,0,0) 15%, rgba(0,0,0,0.60) 59%, rgba(0,0,0,0.90) 100%)"
        }}>
          <Text style={{numberOfLines: 1}} class="font-semibold text-white">{tag().name}</Text>
          <If when={tag().translation}><Text style={{numberOfLines: 1}} class="text-sm text-white">{tag().translation}</Text></If>
        </View>
      </AppButton>
    </View>;
  }
  function entry(word: () => string, pinned: boolean) {
    return <View class="max-w-full flex-row items-center gap-1">
      <View class="shrink"><Chip label={word()} icon={pinned ? "bookmark" : undefined} onPress={() => submit(word())}/></View>
      <MenuButton class="min-h-11 min-w-11 items-center justify-center rounded-full bg-muted"
        accessibilityLabel={t("search.Manage") + " · " + word()}
        items={[{ id: "copy", label: t("search.Copy") }, ...(pinned ? [{ id: "unpin", label: t("search.Unpin") }] :
          [{ id: "pin", label: t("search.Pin") }, { id: "delete", label: t("search.Delete") }])]}
        onSelect={({ id }) => edit(id, word())}><Icon name="more" size={18}/></MenuButton>
    </View>;
  }
  const recent = () => local()?.history.filter(word => !local()!.pins.includes(word)) ?? [];
  void load();
  return <NavPage title={t("navigation.Search")}>
    <Scroll class="flex-1 bg-background" contentClass="gap-4 p-4" keyboardShouldPersistTaps="handled">
      <SearchBar testID="search-words" accessibilityLabel={t("search.Input")} value={input()} clearLabel={t("search.ClearInput")}
        onClear={() => change("")} placeholder={t("search.Placeholder")} onChange={({ value }) => change(value)}
        onSubmit={() => submit(input())}/>
      <SegmentedControl testID="search-kind" accessibilityLabel={t("search.Type")} value={kind()}
        options={kinds().map(item => ({value: item.id, label: item.label, testID: "search-kind-" + item.id}))}
        onChange={value => kind.set(value)}/>
      <View class="flex-row flex-wrap items-center gap-2">
        <If when={kind() !== "user"}><SearchFilterForm kind={kind()} filters={activeFilters()} change={setFilters}
          choices={choices()} opened={loadChoices} /></If>
        <AppButton class="flex-1" variant="primary" icon="search" testID="search-submit" label={t("search.Submit")}
          disabled={!input().trim() || busy()} onPress={() => submit(input())}/>
      </View>
      <If when={local() && kind() !== local()!.defaultType}>
        <AppButton variant="ghost" label={t("search.SaveDefault")} onPress={saveType}/>
      </If>
      <If when={/^\d+$/.test(input().trim())}>
        <AppButton variant="tonal" testID="search-direct" class="min-h-14 flex-row items-center gap-3 rounded-2xl border border-primary bg-accent px-4 py-3"
          accessibilityLabel={t("search.OpenId", { kind: label(kind()) })} disabled={busy()} onPress={() => submit(input(), true)}>
          <Icon name="link" color={token("accent-foreground")}/>
          <View class="flex-1 gap-1"><Text class="font-semibold text-accent-foreground">{t("search.OpenId", { kind: label(kind()) })}</Text>
            <Text class="text-sm text-accent-foreground">{input().trim()}</Text></View>
          <Icon name="chevron-right" color={token("accent-foreground")}/>
        </AppButton>
      </If>
      <If when={status()}><NoticeBar message={status()}/></If>
      <If when={suggestions().length}>
        <SectionHeader title={t("search.Suggestions")}/>
        <View class="overflow-hidden rounded-xl bg-card"><Each of={suggestions()}>{tag =>
          <ListRow icon="search" title={tag().name} subtitle={tag().translation ?? undefined} onPress={() => submit(tag().name)}/>
        }</Each></View>
      </If>
      <If when={local()?.pins.length}><SectionHeader title={t("search.Pinned")}/>
        <View class="flex-row flex-wrap gap-2"><Each of={local()!.pins}>{word => entry(word, true)}</Each></View>
      </If>
      <If when={recent().length}><SectionHeader title={t("search.History")}/>
        <View class="flex-row flex-wrap gap-2"><Each of={recent()}>{word => entry(word, false)}</Each></View>
      </If>
      <If when={uid()}>
        <SectionHeader title={t("search.Trending")}/>
        <SegmentedControl accessibilityLabel={t("search.TrendingType")} value={trendKind()}
          options={kinds().slice(0, 2).map(item => ({ value: item.id, label: item.label, testID: "search-trend-kind-" + item.id }))}
          onChange={loadTrends}/>
        <If when={trendsLoading()}><View class="flex-row gap-2">
          <View class="flex-1"><Skeleton height={128}/></View><View class="flex-1"><Skeleton height={128}/></View>
        </View></If>
        <If when={trendsError()}><ErrorBanner message={trendsError()} action={
          <AppButton variant="outline" icon="refresh" label={t("shell.Retry")} onPress={() => loadTrends(trendKind())}/>
        }/></If>
        <If when={!trendsLoading() && !trendsError() && !trending().length}><EmptyState title={t("home.Empty")} icon="search"/></If>
        <View class="flex-row flex-wrap gap-y-2"><Each of={trending()}>{(tag, index) => tagCard(tag, index)}</Each></View>
      </If>
      <If when={local() && !uid()}><AppButton variant="tonal" icon="user" label={t("search.SignIn")}
        onPress={() => props.login(next => { void load(next); })}/></If>
    </Scroll>
  </NavPage>;
}
