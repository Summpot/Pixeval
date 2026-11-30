import { t } from "nsh/i18n";
import { signal, Text, View } from "nsh";
import { Button, Input, MenuButton } from "nsh/base";
import { PixivSearch } from "pixeval/reader";

export function searchError(failure: unknown) {
  const message = failure instanceof Error ? failure.message : String(failure).replace(/^Error: /, "");
  switch (message) {
    case "search.NumericError":
    case "search.RangeError":
    case "search.DateError":
    case "search.FutureDate":
    case "search.PremiumSort":
    case "search.InvalidSort":
    case "search.DateRange":
    case "search.InvalidMatch":
    case "search.InvalidType":
    case "search.InvalidRatio":
    case "search.InvalidLength":
    case "search.PremiumTime":
    case "search.PremiumLength":
    case "search.ChooseWork":
    case "search.EnterTerm":
    case "search.MembershipError":
    case "search.HistoryRead":
    case "search.HistoryWrite":
    case "search.HistoryDelete":
      return t(message);
    default:
      return message;
  }
}

export type Filters = Parameters<typeof PixivSearch.open>[3];
export type SearchChoices = Awaited<ReturnType<typeof PixivSearch.choices>>;
export const defaults: Filters = {
  target: "partial", sort: "date_desc", ai: false, merge: true, translated: true, includeViolations: false,
  start: "", end: "", content: "", ratio: "", tool: "", widthMin: "", widthMax: "", heightMin: "", heightMax: "",
  language: "", length: "", lengthMin: "", lengthMax: "", original: false, genre: "", replaceable: false,
};
type Choice = { id: string; label: string };
const choices = (...entries: [string, string][]): Choice[] => entries.map(([id, label]) => ({ id, label }));
type TextField = { [K in keyof Filters]: Filters[K] extends string ? K : never }[keyof Filters];
type Flag = { [K in keyof Filters]: Filters[K] extends boolean ? K : never }[keyof Filters];

export function SearchFilterForm(props: {
  kind: string; filters: Filters; change: (value: Filters) => void; choices: SearchChoices | null; opened: () => void;
}) {
  const open = signal(false);
  const any = () => ({ id: "", label: t("search.Any") });
  function write(key: keyof Filters, value: string | boolean) { props.change({ ...props.filters, [key]: value }); }
  function menu(key: TextField, name: string, items: Choice[]) {
    const selected = () => items.find(v => v.id === props.filters[key])?.label ?? props.filters[key];
    return <MenuButton class="min-h-11 justify-center" accessibilityLabel={name + " · " + selected()}
      items={items.map(item => ({ ...item, checked: props.filters[key] === item.id }))}
      onSelect={({ id }) => write(key, id)}><Text>{name + " · " + selected()}</Text></MenuButton>;
  }
  function field(key: TextField, name: string, hint: string) {
    return <View class="flex-1"><Text>{name}</Text><Input class="min-h-11" testID={"search-" + key}
      accessibilityLabel={name} placeholder={hint} value={props.filters[key]} autoCorrect={false}
      onChange={({ value }) => write(key, value)} /></View>;
  }
  function flag(key: Flag, name: string) {
    return <Button class="min-h-11 justify-center" accessibilityState={{ selected: props.filters[key] }}
      onPress={() => write(key, !props.filters[key])}><Text>{name + " · " + (props.filters[key] ? t("search.On") : t("search.Off"))}</Text></Button>;
  }
  return <View class="gap-2">
    <Button class="min-h-11 justify-center" onPress={() => { open.set(!open()); if (open()) props.opened(); }}>
      <Text>{open() ? t("search.HideFilters") : t("search.Filters")}</Text></Button>
    <If when={open()}><View class="gap-2">
      {menu("target", t("search.Match"), choices(["partial", t("search.Partial")], ["exact", t("search.Exact")],
        ["text", props.kind === "novel" ? t("search.FullText") : t("search.TitleCaption")], ["keyword", t("search.Keyword")]))}
      {menu("sort", t("search.Sort"), choices(["date_desc", t("search.Newest")], ["date_asc", t("search.Oldest")], ["popular_desc", t("search.Popularity")]))}
      <View class="flex-row gap-2">{field("start", t("search.Start"), "YYYY-MM-DD")}{field("end", t("search.End"), "YYYY-MM-DD")}</View>
      <If when={props.kind === "illust"}>
        {menu("content", t("search.WorkType"), [any(), ...choices(["illust", t("search.Illustration")], ["manga", t("search.Manga")], ["ugoira", t("search.Ugoira")])])}
        {menu("ratio", t("search.Ratio"), [any(), ...choices(["horizontal", t("search.Horizontal")], ["vertical", t("search.Vertical")], ["square", t("search.Square")])])}
        <View class="flex-row gap-2">{field("widthMin", t("search.WidthMin"), t("search.Pixels"))}{field("widthMax", t("search.WidthMax"), t("search.Pixels"))}</View>
        <View class="flex-row gap-2">{field("heightMin", t("search.HeightMin"), t("search.Pixels"))}{field("heightMax", t("search.HeightMax"), t("search.Pixels"))}</View>
        <If when={props.choices?.tools.length}>{menu("tool", t("search.Tool"), [any(), ...(props.choices?.tools ?? []).map(t => ({ id: t, label: t }))])}</If>
        <If when={!props.choices?.tools.length}>{field("tool", t("search.Tool"), t("search.ToolName"))}</If>
      </If>
      <If when={props.kind === "novel"}>
        <If when={props.choices?.languages.length}>{menu("language", t("search.Language"), [any(), ...(props.choices?.languages ?? [])])}</If>
        <If when={!props.choices?.languages.length}>{field("language", t("search.Language"), t("search.LanguageCode"))}</If>
        {menu("length", t("search.Length"), [any(), ...choices(["text_length", t("search.Characters")], ["word_count", t("search.Words")], ["reading_time", t("search.ReadingTime")])])}
        <If when={props.filters.length}><View class="flex-row gap-2">{field("lengthMin", t("search.LengthMin"), t("search.Any"))}{field("lengthMax", t("search.LengthMax"), t("search.Any"))}</View></If>
        {flag("original", t("search.Original"))}
        <If when={props.filters.original && props.choices?.genres.length}>{menu("genre", t("search.Genre"), [any(), ...(props.choices?.genres ?? [])])}</If>
        <If when={props.filters.original && !props.choices?.genres.length}>{field("genre", t("search.OriginalGenre"), t("search.GenreId"))}</If>
        {flag("replaceable", t("search.Replaceable"))}
      </If>
      {flag("ai", t("search.Ai"))}{flag("merge", t("search.Merge"))}
      {flag("translated", t("search.Translated"))}{flag("includeViolations", t("search.Violations"))}
      <Button class="min-h-11 justify-center" onPress={() => props.change({ ...defaults })}><Text>{t("search.Reset")}</Text></Button>
    </View></If>
  </View>;
}
