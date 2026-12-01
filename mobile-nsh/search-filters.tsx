import { t } from "nsh/i18n";
import { signal, Text, View } from "nsh";
import { AppButton } from "./ui/button";
import { Chip } from "./ui/chip";
import { SettingSwitchRow } from "./ui/controls";
import { TextField } from "./ui/input";
import { BottomSheet } from "./ui/sheet";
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
type TextKey = { [K in keyof Filters]: Filters[K] extends string ? K : never }[keyof Filters];
type Flag = { [K in keyof Filters]: Filters[K] extends boolean ? K : never }[keyof Filters];

export function SearchFilterForm(props: {
  kind: string; filters: Filters; change: (value: Filters) => void; choices: SearchChoices | null; opened: () => void;
}) {
  const open = signal(false), draft = signal<Filters>({ ...defaults });
  const any = () => ({ id: "", label: t("search.Any") });
  const count = () => (Object.keys(defaults) as (keyof Filters)[]).filter(key => props.filters[key] !== defaults[key]).length;
  function begin() {
    draft.set({ ...props.filters });
    open.set(true);
    props.opened();
  }
  function write(key: keyof Filters, value: string | boolean) { draft.set({ ...draft(), [key]: value }); }
  function optionGroup(key: TextKey, name: string, items: Choice[]) {
    return <View class="gap-2">
      <Text role="header" class="font-semibold text-card-foreground">{name}</Text>
      <View class="flex-row flex-wrap gap-2">
        <Each of={items}>{item => <Chip label={item().label} testID={"search-option-" + key + "-" + (item().id || "any")}
          selected={draft()[key] === item().id} onPress={() => write(key, item().id)} />}</Each>
      </View>
    </View>;
  }
  function field(key: TextKey, name: string, hint: string, numeric = false) {
    return <TextField class="min-w-0 flex-1" label={name} testID={"search-" + key}
      placeholder={hint} value={draft()[key]} autoCorrect={false} keyboardType={numeric ? "number-pad" : "default"}
      onChange={({ value }) => write(key, value)} />;
  }
  function flag(key: Flag, name: string) {
    return <SettingSwitchRow label={name} testID={"search-" + key} checked={draft()[key]} onChange={checked => write(key, checked)}/>;
  }
  return <View class="self-start">
    <Chip icon="filter" label={t("search.FilterCount", { count: String(count()) })} testID="search-filter-trigger"
      accessibilityLabel={count() ? t("search.FilterCount", { count: String(count()) }) : t("search.Filters")}
      selected={count() > 0} onPress={begin}/>
    <BottomSheet title={t("search.Filters")} testID="search-filter-sheet" open={open()} onOpenChange={value => open.set(value)}
      footer={<View class="flex-row gap-2 pt-2">
        <AppButton class="flex-1" variant="outline" testID="search-filter-reset" label={t("search.Reset")} onPress={() => draft.set({ ...defaults })}/>
        <AppButton class="flex-1" variant="primary" testID="search-filter-apply" label={t("search.ApplyFilters")}
          onPress={() => { props.change({ ...draft() }); open.set(false); }}/>
      </View>}>
      <View class="gap-4">
        {optionGroup("target", t("search.Match"), choices(["partial", t("search.Partial")], ["exact", t("search.Exact")],
          ["text", props.kind === "novel" ? t("search.FullText") : t("search.TitleCaption")], ["keyword", t("search.Keyword")]))}
        {optionGroup("sort", t("search.Sort"), choices(["date_desc", t("search.Newest")], ["date_asc", t("search.Oldest")], ["popular_desc", t("search.Popularity")]))}
        <View class="flex-row gap-2">{field("start", t("search.Start"), "YYYY-MM-DD")}{field("end", t("search.End"), "YYYY-MM-DD")}</View>
        <If when={props.kind === "illust"}>
          {optionGroup("content", t("search.WorkType"), [any(), ...choices(["illust", t("search.Illustration")], ["manga", t("search.Manga")], ["ugoira", t("search.Ugoira")])])}
          {optionGroup("ratio", t("search.Ratio"), [any(), ...choices(["horizontal", t("search.Horizontal")], ["vertical", t("search.Vertical")], ["square", t("search.Square")])])}
          <View class="flex-row gap-2">{field("widthMin", t("search.WidthMin"), t("search.Pixels"), true)}{field("widthMax", t("search.WidthMax"), t("search.Pixels"), true)}</View>
          <View class="flex-row gap-2">{field("heightMin", t("search.HeightMin"), t("search.Pixels"), true)}{field("heightMax", t("search.HeightMax"), t("search.Pixels"), true)}</View>
          <If when={props.choices?.tools.length}>{optionGroup("tool", t("search.Tool"), [any(), ...(props.choices?.tools ?? []).map(t => ({ id: t, label: t }))])}</If>
          <If when={!props.choices?.tools.length}>{field("tool", t("search.Tool"), t("search.ToolName"))}</If>
        </If>
        <If when={props.kind === "novel"}>
          <If when={props.choices?.languages.length}>{optionGroup("language", t("search.Language"), [any(), ...(props.choices?.languages ?? [])])}</If>
          <If when={!props.choices?.languages.length}>{field("language", t("search.Language"), t("search.LanguageCode"))}</If>
          {optionGroup("length", t("search.Length"), [any(), ...choices(["text_length", t("search.Characters")], ["word_count", t("search.Words")], ["reading_time", t("search.ReadingTime")])])}
          <If when={draft().length}><View class="flex-row gap-2">{field("lengthMin", t("search.LengthMin"), t("search.Any"), true)}{field("lengthMax", t("search.LengthMax"), t("search.Any"), true)}</View></If>
          {flag("original", t("search.Original"))}
          <If when={draft().original && props.choices?.genres.length}>{optionGroup("genre", t("search.Genre"), [any(), ...(props.choices?.genres ?? [])])}</If>
          <If when={draft().original && !props.choices?.genres.length}>{field("genre", t("search.OriginalGenre"), t("search.GenreId"))}</If>
          {flag("replaceable", t("search.Replaceable"))}
        </If>
        {flag("ai", t("search.Ai"))}{flag("merge", t("search.Merge"))}
        {flag("translated", t("search.Translated"))}{flag("includeViolations", t("search.Violations"))}
      </View>
    </BottomSheet>
  </View>;
}
