import { cleanup, safeArea, Scroll, signal, Text, View, windowSize } from "nsh";
import { Button, Input, MenuButton, Sheet } from "nsh/base";
import { Novel } from "pixeval/reader";

type Appearance = Awaited<ReturnType<typeof Novel.appearance>>;
const themes = [
  { id: "system", label: "跟随系统" }, { id: "light", label: "浅色" }, { id: "sepia", label: "护眼" },
  { id: "dark", label: "深色" }, { id: "black", label: "纯黑" },
];
const fonts = [
  { id: "serif", label: "衬线" }, { id: "sans-serif", label: "无衬线" }, { id: "system-ui", label: "系统字体" },
];

function Stepper(props: { name: string; value: number; unit?: string; min: number; max: number; step: number; change: (n: number) => void }) {
  return (
    <View class="flex-row items-center justify-between">
      <Text class="flex-1">{props.name}</Text>
      <Button class="min-h-11 min-w-11 items-center justify-center" accessibilityLabel={`减小${props.name}`}
        disabled={props.value <= props.min} onPress={() => props.change(Math.max(props.min, props.value - props.step))}><Text>−</Text></Button>
      <Text>{`${props.value}${props.unit ?? ""}`}</Text>
      <Button class="min-h-11 min-w-11 items-center justify-center" accessibilityLabel={`增大${props.name}`}
        disabled={props.value >= props.max} onPress={() => props.change(Math.min(props.max, props.value + props.step))}><Text>＋</Text></Button>
    </View>
  );
}

export function NovelAppearanceSettings() {
  const open = signal(false);
  const draft = signal<Appearance | null>(null);
  const error = signal("");
  const busy = signal(false);
  let active = true;
  cleanup(() => { active = false; });
  function update(value: Partial<Appearance>) {
    const prior = draft();
    if (prior) draft.set({ ...prior, ...value });
  }
  async function show() {
    if (busy()) return;
    busy.set(true);
    error.set("");
    try {
      const value = await Novel.appearance();
      if (active) { draft.set(value); open.set(true); }
    } catch (failure) {
      if (active) error.set(String(failure));
    } finally { if (active) busy.set(false); }
  }
  async function save() {
    const value = draft();
    if (!value || busy()) return;
    busy.set(true);
    error.set("");
    try {
      await Novel.setAppearance(value);
      if (active) open.set(false);
    } catch (failure) {
      if (active) error.set(failure instanceof Error ? failure.message : String(failure));
    } finally { if (active) busy.set(false); }
  }
  return (
    <>
      <Button accessibilityLabel="打开小说排版" class="min-h-11 min-w-11 justify-center" disabled={busy()} onPress={show}><Text>排版</Text></Button>
      <If when={!open() && error()}><Text>{error()}</Text></If>
      <Sheet open={open()} onOpenChange={({ open: next }) => open.set(next)} closeOnSwipe
        accessibilityLabel="小说排版" backdropClass="bg-scrim" popupClass="rounded-t-2xl bg-background"
        popupStyle={{ paddingHorizontal: 16, paddingBottom: 4 + safeArea().bottom }}>
        <If when={draft()}>
          <View class="flex-row items-center justify-between">
            <Button class="min-h-11 justify-center" onPress={() => open.set(false)}><Text>取消</Text></Button>
            <Text class="font-semibold">小说排版</Text>
            <Button class="min-h-11 justify-center" disabled={busy()} onPress={save}><Text>应用</Text></Button>
          </View>
          <Scroll style={{ height: Math.min(520, windowSize().height * .6) }} contentClass="gap-1">
            <MenuButton class="min-h-11 justify-center" accessibilityLabel="选择阅读主题"
              items={themes.map(item => ({ ...item, checked: item.id === draft()!.theme }))}
              onSelect={({ id }) => update({ theme: id, foreground: "", background: "" })}>
              <Text>{`主题 · ${themes.find(item => item.id === draft()!.theme)?.label}`}</Text>
            </MenuButton>
            <MenuButton class="min-h-11 justify-center" accessibilityLabel="选择正文字体"
              items={fonts.map(item => ({ ...item, checked: item.id === draft()!.font }))}
              onSelect={({ id }) => update({ font: id })}>
              <Text>{`字体 · ${fonts.find(item => item.id === draft()!.font)?.label}`}</Text>
            </MenuButton>
            <Stepper name="字号" value={draft()!.size} min={12} max={36} step={2} change={size => update({ size })} />
            <Stepper name="字重" value={draft()!.weight} min={300} max={800} step={100} change={weight => update({ weight })} />
            <Stepper name="行高" value={draft()!.lineHeight} unit="%" min={100} max={260} step={10} change={lineHeight => update({ lineHeight })} />
            <Stepper name="页边距" value={draft()!.margin} min={0} max={40} step={2} change={margin => update({ margin })} />
            <Stepper name="宽屏最大行宽" value={draft()!.wideColumns} unit=" em" min={24} max={70} step={2}
              change={wideColumns => update({ wideColumns })} />
            <Text>文字颜色</Text>
            <Input class="min-h-11" accessibilityLabel="文字颜色" placeholder="主题默认或 #RRGGBB" value={draft()!.foreground}
              autoCapitalize="none" autoCorrect={false} onChange={({ value }) => update({ foreground: value.trim() })} />
            <Text>背景颜色</Text>
            <Input class="min-h-11" accessibilityLabel="背景颜色" placeholder="主题默认或 #RRGGBB" value={draft()!.background}
              autoCapitalize="none" autoCorrect={false} onChange={({ value }) => update({ background: value.trim() })} />
          </Scroll>
          <If when={error()}><Text>{error()}</Text></If>
        </If>
      </Sheet>
    </>
  );
}
