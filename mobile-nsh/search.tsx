import { t } from "nsh/i18n";
import { cleanup, Clipboard, Scroll, signal, Text, View } from "nsh";
import { Button, Input, MenuButton, NavPage } from "nsh/base";
import { DiscoveryCover, MobileAccounts, PixivLinks, PixivSearch } from "pixeval/reader";
import { type Accounts } from "./accounts";
import { type LinkTarget } from "./pixiv-links";
import { SearchFilterForm, defaults, searchError, type Filters, type SearchChoices } from "./search-filters";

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
    trendKind.set(type); trending.set([]);
    try {
      const tags = await PixivSearch.trending(uid(), type);
      if (active && rev === trends) trending.set(tags);
    } catch (e) { if (rev === trends) failure(e); }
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
  function tagRow(tag: () => Tag) {
    return <Button class="min-h-11 flex-row items-center gap-2" onPress={() => submit(tag().name)}>
      <If when={tag().cover}><View class="w-11 h-11"><DiscoveryCover url={tag().cover!} /></View></If>
      <Text>{tag().translation ? tag().name + " · " + tag().translation : tag().name}</Text>
    </Button>;
  }
  function entry(word: () => string, pinned: boolean) {
    return <View class="flex-row gap-2">
      <Button class="min-h-11 flex-1 justify-center" onPress={() => submit(word())}><Text>{word()}</Text></Button>
      <MenuButton class="min-h-11 justify-center" accessibilityLabel={t("search.Manage") + " · " + word()}
        items={[{ id: "copy", label: t("search.Copy") }, ...(pinned ? [{ id: "unpin", label: t("search.Unpin") }] :
          [{ id: "pin", label: t("search.Pin") }, { id: "delete", label: t("search.Delete") }])]}
        onSelect={({ id }) => edit(id, word())}><Text>{t("search.Manage")}</Text></MenuButton>
    </View>;
  }
  void load();
  return <NavPage title={t("navigation.Search")}>
    <Scroll class="flex-1" contentClass="gap-2 p-3" keyboardShouldPersistTaps="handled">
      <Input class="min-h-11" testID="search-words" accessibilityLabel={t("search.Input")} value={input()}
        placeholder={t("search.Placeholder")} onChange={({ value }) => change(value)} />
      <View class="flex-row gap-2">
        <MenuButton class="min-h-11 flex-1 justify-center" accessibilityLabel={t("search.Type") + " · " + label(kind())}
          items={kinds().map(item => ({ ...item, checked: item.id === kind() }))} onSelect={({ id }) => kind.set(id)}>
          <Text>{label(kind())}</Text></MenuButton>
        <Button class="min-h-11 flex-1 justify-center" disabled={!input().trim() || busy()} onPress={() => submit(input())}><Text>{t("search.Submit")}</Text></Button>
      </View>
      <If when={kind() !== "user"}><SearchFilterForm kind={kind()} filters={activeFilters()} change={setFilters}
        choices={choices()} opened={loadChoices} /></If>
      <If when={local() && kind() !== local()!.defaultType}><Button class="min-h-11 justify-center" onPress={saveType}><Text>{t("search.SaveDefault")}</Text></Button></If>
      <If when={/^\d+$/.test(input().trim())}><Button class="min-h-11 justify-center" disabled={busy()} onPress={() => submit(input(), true)}>
        <Text>{t("search.OpenId", { kind: label(kind()) })}</Text></Button></If>
      <If when={status()}><Text>{status()}</Text></If>
      <If when={suggestions().length}><Text class="font-semibold">{t("search.Suggestions")}</Text><Each of={suggestions()}>{tag => tagRow(tag)}</Each></If>
      <If when={local()?.pins.length}><Text class="font-semibold">{t("search.Pinned")}</Text><Each of={local()!.pins}>{word => entry(word, true)}</Each></If>
      <If when={local()?.history.some(word => !local()!.pins.includes(word))}><Text class="font-semibold">{t("search.History")}</Text>
        <Each of={local()!.history.filter(word => !local()!.pins.includes(word))}>{word => entry(word, false)}</Each></If>
      <If when={uid()}>
        <MenuButton class="min-h-11 justify-center" accessibilityLabel={t("search.TrendingType")}
          items={kinds().slice(0, 2).map(item => ({ ...item, checked: item.id === trendKind() }))} onSelect={({ id }) => loadTrends(id)}>
          <Text>{t("search.Trending") + " · " + label(trendKind())}</Text></MenuButton>
        <Each of={trending()}>{tag => tagRow(tag)}</Each>
      </If>
      <If when={local() && !uid()}><Button class="min-h-11 justify-center" onPress={() => props.login(next => { void load(next); })}>
        <Text>{t("search.SignIn")}</Text></Button></If>
    </Scroll>
  </NavPage>;
}
