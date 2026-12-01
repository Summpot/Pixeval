import { t } from "nsh/i18n";
import { cleanup, signal, Text, View } from "nsh";
import { MenuButton } from "nsh/base";
import { Discovery } from "pixeval/reader";
import { workFilterChanges } from "./relations";
import { AppButton } from "./ui/button";
import { Chip } from "./ui/chip";
import { TextField } from "./ui/input";
import { BottomSheet } from "./ui/sheet";

export type AppliedFilter = Awaited<ReturnType<typeof Discovery.filterWorks>>;

export function DetailBlockMenu(props: {
  author?: string; tags: string[]; block: (author: boolean, value: string) => Promise<void>;
}) {
  const busy = signal(false), notice = signal("");
  let active = true;
  cleanup(() => { active = false; });
  const choices = () => [
    ...(props.author ? [{ id: "author", label: t("works.BlockThisAuthor"), value: props.author }] : []),
    ...props.tags.filter(tag => tag.trim()).map(tag => ({ id: "tag:" + tag, label: "#" + tag, value: tag })),
  ];
  async function select(id: string) {
    const item = choices().find(choice => choice.id === id);
    if (!item || busy()) return;
    busy.set(true); notice.set("");
    try {
      await props.block(id === "author", item.value);
      workFilterChanges.notify();
      if (active) notice.set(id === "author" ? t("works.AuthorBlocked") : t("works.TagBlocked", { tag: item.value }));
    } catch (error) {
      if (active) notice.set(error instanceof Error ? error.message : String(error));
    } finally { if (active) busy.set(false); }
  }
  return <If when={choices().length}><View class="gap-1">
    <MenuButton class="min-h-11 justify-center" disabled={busy()} accessibilityLabel={t("works.BlockFromDetail")}
      items={choices().map(({id, label}) => ({id, label}))} onSelect={({id}) => void select(id)}>
      <Text>{t("works.BlockFromDetail")}</Text></MenuButton>
    <If when={notice()}><Text>{notice()}</Text></If>
  </View></If>;
}

export function WorkFilter(props: { handle: number; saved: AppliedFilter; close: () => void }) {
  const expression = signal(props.saved.expression), tags = signal(props.saved.blockedTags.join("\n"));
  const suggestions = signal<string[]>([]), error = signal(""), saving = signal(false);
  let version = 0, active = true;
  cleanup(() => { active = false; ++version; });
  async function inspect(text: string) {
    expression.set(text);
    const revision = ++version;
    try {
      const result = await Discovery.inspectFilter(props.handle, text);
      if (active && revision === version) { error.set(result.error); suggestions.set(result.suggestions); }
    } catch (reason) { if (active && revision === version) error.set(String(reason)); }
  }
  async function save() {
    if (saving()) return;
    saving.set(true);
    try {
      await Discovery.saveFilter(props.handle, expression(), tags().split(/\r?\n/));
      workFilterChanges.notify();
    } catch (reason) { if (active) error.set(String(reason)); }
    finally { if (active) saving.set(false); }
  }
  void inspect(expression());
  const blocked = () => [...new Set(tags().split(/\r?\n/).map(tag => tag.trim()).filter(Boolean))];
  return <BottomSheet open title={t("discovery.Filter")} testID="work-filter-sheet"
    onOpenChange={open => { if (!open && !saving()) props.close(); }}
    footer={<View class="flex-row gap-2 pt-2">
      <AppButton variant="outline" class="flex-1" disabled={saving()} label={t("files.Cancel")} onPress={props.close}/>
      <AppButton class="flex-1" loading={saving()} disabled={saving()} label={t("works.Apply")} onPress={save}/>
    </View>}>
    <TextField testID="work-filter-expression" label={t("works.Expression")} error={error()}
      placeholder={t("works.Example")} value={expression()} onChange={({value})=>void inspect(value)}/>
    <If when={suggestions().length}><Text class="text-sm text-muted-foreground">{t("works.Complete")}</Text>
      <View class="flex-row flex-wrap gap-2"><Each of={suggestions()} key={word=>word}>{word=>
        <Chip label={word()} onPress={()=>void inspect(word())}/>}</Each></View></If>
    <TextField multiline label={t("works.Tags")} placeholder={t("works.TagLines")} value={tags()}
      onChange={({value})=>tags.set(value)}/>
    <View class="flex-row flex-wrap gap-2"><Each of={blocked()} key={tag=>tag}>{tag=>
      <Chip label={tag()} removeLabel={t("relations.RemoveTag",{name:tag()})}
        onRemove={()=>tags.set(blocked().filter(item=>item!==tag()).join("\n"))}/>}</Each></View>
  </BottomSheet>;
}
