import { cleanup, signal, Text, View } from "nsh";
import { Button, Input, MenuButton } from "nsh/base";
import { Discovery } from "pixeval/reader";

export type AppliedFilter = Awaited<ReturnType<typeof Discovery.filterWorks>>;
export function WorkFilter(props: { handle: number; saved: AppliedFilter; close: () => void; applied: (value: AppliedFilter) => void }) {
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
      const saved = await Discovery.filterWorks(props.handle);
      if (active) props.applied(saved);
    } catch (reason) { if (active) error.set(String(reason)); }
    finally { if (active) saving.set(false); }
  }
  void inspect(expression());
  return <View class="gap-2">
    <Input class="min-h-11" accessibilityLabel="筛选表达式" placeholder="筛选表达式，例如 #海 -ai"
      value={expression()} onChange={({value}) => inspect(value)} />
    <If when={suggestions().length > 0}><MenuButton class="min-h-11" accessibilityLabel="筛选补全"
      items={suggestions().map((label,i) => ({id:String(i),label}))}
      onSelect={({id}) => { const text = suggestions()[Number(id)]; if (text !== undefined) void inspect(text); }}>
      <Text>筛选补全</Text></MenuButton></If>
    <Input class="min-h-11" multiline accessibilityLabel="屏蔽标签" placeholder="屏蔽标签，每行一个"
      value={tags()} onChange={({value}) => tags.set(value)} />
    <If when={error()}><Text>{error()}</Text></If>
    <View class="flex-row gap-2"><Button class="min-h-11" disabled={saving()} onPress={props.close}><Text>取消</Text></Button>
      <Button class="min-h-11" disabled={saving()} onPress={save}><Text>应用筛选</Text></Button></View>
  </View>;
}
