import { cleanup, Scroll, signal, Text, View, windowSize } from "nsh";
import { Button, Input, MenuButton } from "nsh/base";
import { Novel } from "pixeval/reader";
import { ReaderSheet } from "./reader-sheet";

type Appearance = Awaited<ReturnType<typeof Novel.appearance>>;
const themes = [
  { id: "system", label: "跟随系统" }, { id: "light", label: "浅色" }, { id: "sepia", label: "护眼" },
  { id: "dark", label: "深色" }, { id: "black", label: "纯黑" },
];
const fonts = [
  { id: "serif", label: "衬线" }, { id: "sans-serif", label: "无衬线" }, { id: "system-ui", label: "系统字体" },
  { id: "noto-sans-sc", label: "内置 Noto Sans SC" },
];

function ReaderChoice(props: {
  inline: boolean; name: string; label: string; items: { id: string; label: string }[];
  selected: string; choose: (id: string) => void;
}) {
  const expanded = signal(false);
  return <>
    <If when={!props.inline}><MenuButton class="min-h-11 justify-center" accessibilityLabel={props.name}
      items={props.items.map(item => ({ ...item, checked: item.id === props.selected }))}
      onSelect={({ id }) => props.choose(id)}><Text>{props.label}</Text></MenuButton></If>
    <If when={props.inline}>
      <Button class="min-h-11 justify-center" accessibilityLabel={props.name} accessibilityState={{ expanded: expanded() }}
        onPress={() => expanded.set(!expanded())}><Text>{props.label}</Text></Button>
      <If when={expanded()}><Each of={props.items}>{item =>
        <Button class="min-h-11 justify-center" accessibilityState={{ selected: props.selected === item().id }}
          onPress={() => { props.choose(item().id); expanded.set(false); }}><Text>{item().label}</Text></Button>
      }</Each></If>
    </If>
  </>;
}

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
  const inline = signal(false);
  const mode = Novel.useActivityPanels();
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
      const [value, activity] = await Promise.all([Novel.appearance(), mode]);
      if (active) { draft.set(value); inline.set(activity); open.set(true); }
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
      <ReaderSheet inline={inline()} open={open()} change={next => open.set(next)} name="小说排版" padding={16}>
        <If when={draft()}>
          <View class="flex-row items-center justify-between">
            <Button class="min-h-11 justify-center" onPress={() => open.set(false)}><Text>取消</Text></Button>
            <Text class="font-semibold">小说排版</Text>
            <Button class="min-h-11 justify-center" disabled={busy()} onPress={save}><Text>应用</Text></Button>
          </View>
          <Scroll style={{ height: Math.min(520, windowSize().height * .6) }} contentClass="gap-1">
            <ReaderChoice inline={inline()} name="选择阅读主题" items={themes} selected={draft()!.theme}
              label={`主题 · ${themes.find(item => item.id === draft()!.theme)?.label}`}
              choose={theme => update({ theme, foreground: "", background: "" })} />
            <ReaderChoice inline={inline()} name="选择正文字体" items={fonts} selected={draft()!.font}
              label={`字体 · ${fonts.find(item => item.id === draft()!.font)?.label}`}
              choose={font => update({ font })} />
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
      </ReaderSheet>
    </>
  );
}
