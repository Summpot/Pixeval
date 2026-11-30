import { signal, Text, View } from "nsh";
import { Button, Input, MenuButton } from "nsh/base";
import { PixivSearch } from "pixeval/reader";

export type Filters = Parameters<typeof PixivSearch.open>[3];
export type SearchChoices = Awaited<ReturnType<typeof PixivSearch.choices>>;
export const defaults: Filters = {
  target: "partial", sort: "date_desc", ai: false, merge: true, translated: true, includeViolations: false,
  start: "", end: "", content: "", ratio: "", tool: "", widthMin: "", widthMax: "", heightMin: "", heightMax: "",
  language: "", length: "", lengthMin: "", lengthMax: "", original: false, genre: "", replaceable: false,
};
type Choice = { id: string; label: string };
const choices = (...entries: [string, string][]): Choice[] => entries.map(([id, label]) => ({ id, label }));
const any = { id: "", label: "不限" };
type TextField = { [K in keyof Filters]: Filters[K] extends string ? K : never }[keyof Filters];
type Flag = { [K in keyof Filters]: Filters[K] extends boolean ? K : never }[keyof Filters];

export function SearchFilterForm(props: {
  kind: string; filters: Filters; change: (value: Filters) => void; choices: SearchChoices | null; opened: () => void;
}) {
  const open = signal(false);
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
      onPress={() => write(key, !props.filters[key])}><Text>{name + (props.filters[key] ? " · 开" : " · 关")}</Text></Button>;
  }
  return <View class="gap-2">
    <Button class="min-h-11 justify-center" onPress={() => { open.set(!open()); if (open()) props.opened(); }}>
      <Text>{open() ? "收起搜索条件" : "搜索条件"}</Text></Button>
    <If when={open()}><View class="gap-2">
      {menu("target", "匹配方式", choices(["partial", "标签部分匹配"], ["exact", "标签完全匹配"],
        ["text", props.kind === "novel" ? "正文" : "标题和简介"], ["keyword", "关键词"]))}
      {menu("sort", "排序", choices(["date_desc", "最新"], ["date_asc", "最早"], ["popular_desc", "人气 · Premium"]))}
      <View class="flex-row gap-2">{field("start", "开始日期", "YYYY-MM-DD")}{field("end", "结束日期", "YYYY-MM-DD")}</View>
      <If when={props.kind === "illust"}>
        {menu("content", "作品类型", [any, ...choices(["illust", "插画"], ["manga", "漫画"], ["ugoira", "动图"])])}
        {menu("ratio", "宽高比", [any, ...choices(["horizontal", "横向"], ["vertical", "纵向"], ["square", "正方形"])])}
        <View class="flex-row gap-2">{field("widthMin", "最小宽度", "像素")}{field("widthMax", "最大宽度", "像素")}</View>
        <View class="flex-row gap-2">{field("heightMin", "最小高度", "像素")}{field("heightMax", "最大高度", "像素")}</View>
        <If when={props.choices?.tools.length}>{menu("tool", "创作工具", [any, ...(props.choices?.tools ?? []).map(t => ({ id: t, label: t }))])}</If>
        <If when={!props.choices?.tools.length}>{field("tool", "创作工具", "工具名")}</If>
      </If>
      <If when={props.kind === "novel"}>
        <If when={props.choices?.languages.length}>{menu("language", "小说语言", [any, ...(props.choices?.languages ?? [])])}</If>
        <If when={!props.choices?.languages.length}>{field("language", "小说语言", "语言代码")}</If>
        {menu("length", "篇幅", [any, ...choices(["text_length", "字符数"], ["word_count", "词数"], ["reading_time", "阅读时间（分钟）"])])}
        <If when={props.filters.length}><View class="flex-row gap-2">{field("lengthMin", "最小篇幅", "不限")}{field("lengthMax", "最大篇幅", "不限")}</View></If>
        {flag("original", "仅原创")}
        <If when={props.filters.original && props.choices?.genres.length}>{menu("genre", "题材", [any, ...(props.choices?.genres ?? [])])}</If>
        <If when={props.filters.original && !props.choices?.genres.length}>{field("genre", "原创题材", "题材 ID")}</If>
        {flag("replaceable", "仅可替换角色")}
      </If>
      {flag("ai", "AI 搜索条件")}{flag("merge", "合并普通关键词结果")}
      {flag("translated", "包括翻译标签")}{flag("includeViolations", "包括可能违规的作品")}
      <Button class="min-h-11 justify-center" onPress={() => props.change({ ...defaults })}><Text>重置搜索条件</Text></Button>
    </View></If>
  </View>;
}
