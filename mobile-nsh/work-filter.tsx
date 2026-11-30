import { t } from "nsh/i18n";
import { cleanup, signal, Text, View } from "nsh";
import { Button, Input, MenuButton } from "nsh/base";
import { Discovery } from "pixeval/reader";
import { workFilterChanges } from "./relations";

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
  return <View class="gap-2">
    <Input class="min-h-11" accessibilityLabel={t("works.Expression")} placeholder={t("works.Example")}
      value={expression()} onChange={({value}) => inspect(value)} />
    <If when={suggestions().length > 0}><MenuButton class="min-h-11" accessibilityLabel={t("works.Complete")}
      items={suggestions().map((label,i) => ({id:String(i),label}))}
      onSelect={({id}) => { const text = suggestions()[Number(id)]; if (text !== undefined) void inspect(text); }}>
      <Text>{t("works.Complete")}</Text></MenuButton></If>
    <Input class="min-h-11" multiline accessibilityLabel={t("works.Tags")} placeholder={t("works.TagLines")}
      value={tags()} onChange={({value}) => tags.set(value)} />
    <If when={error()}><Text>{error()}</Text></If>
    <View class="flex-row gap-2"><Button class="min-h-11" disabled={saving()} onPress={props.close}><Text>{t("files.Cancel")}</Text></Button>
      <Button class="min-h-11" disabled={saving()} onPress={save}><Text>{t("works.Apply")}</Text></Button></View>
  </View>;
}
