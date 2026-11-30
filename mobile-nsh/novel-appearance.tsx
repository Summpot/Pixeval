import { t } from "nsh/i18n";
import { cleanup, Scroll, signal, Text, View, windowSize } from "nsh";
import { Button, Input, MenuButton } from "nsh/base";
import { Novel } from "pixeval/reader";
import { ReaderSheet } from "./reader-sheet";

type Appearance = Awaited<ReturnType<typeof Novel.appearance>>;
const themes = () => [
  { id: "system", label: t("reader.System") }, { id: "light", label: t("reader.Light") }, { id: "sepia", label: t("reader.Sepia") },
  { id: "dark", label: t("reader.Dark") }, { id: "black", label: t("reader.Black") },
];
const fonts = () => [
  { id: "serif", label: t("reader.Serif") }, { id: "sans-serif", label: t("reader.Sans") }, { id: "system-ui", label: t("reader.SystemFont") },
  { id: "noto-sans-sc", label: t("reader.BundledFont") },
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
      <Button class="min-h-11 min-w-11 items-center justify-center" accessibilityLabel={t("reader.Decrease", {name: props.name})}
        disabled={props.value <= props.min} onPress={() => props.change(Math.max(props.min, props.value - props.step))}><Text>−</Text></Button>
      <Text>{`${props.value}${props.unit ?? ""}`}</Text>
      <Button class="min-h-11 min-w-11 items-center justify-center" accessibilityLabel={t("reader.Increase", {name: props.name})}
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
      <Button accessibilityLabel={t("reader.OpenAppearance")} class="min-h-11 min-w-11 justify-center" disabled={busy()} onPress={show}><Text>{t("reader.AppearanceButton")}</Text></Button>
      <If when={!open() && error()}><Text>{error()}</Text></If>
      <ReaderSheet inline={inline()} open={open()} change={next => open.set(next)} name={t("reader.Appearance")} padding={16}>
        <If when={draft()}>
          <View class="flex-row items-center justify-between">
            <Button class="min-h-11 justify-center" onPress={() => open.set(false)}><Text>{t("files.Cancel")}</Text></Button>
            <Text class="font-semibold">{t("reader.Appearance")}</Text>
            <Button class="min-h-11 justify-center" disabled={busy()} onPress={save}><Text>{t("reader.Apply")}</Text></Button>
          </View>
          <Scroll style={{ height: Math.min(520, windowSize().height * .6) }} contentClass="gap-1">
            <ReaderChoice inline={inline()} name={t("reader.ChooseTheme")} items={themes()} selected={draft()!.theme}
              label={t("reader.Theme", {value: themes().find(item => item.id === draft()!.theme)?.label ?? draft()!.theme})}
              choose={theme => update({ theme, foreground: "", background: "" })} />
            <ReaderChoice inline={inline()} name={t("reader.ChooseFont")} items={fonts()} selected={draft()!.font}
              label={t("reader.Font", {value: fonts().find(item => item.id === draft()!.font)?.label ?? draft()!.font})}
              choose={font => update({ font })} />
            <Stepper name={t("reader.Size")} value={draft()!.size} min={12} max={36} step={2} change={size => update({ size })} />
            <Stepper name={t("reader.Weight")} value={draft()!.weight} min={300} max={800} step={100} change={weight => update({ weight })} />
            <Stepper name={t("reader.Height")} value={draft()!.lineHeight} unit="%" min={100} max={260} step={10} change={lineHeight => update({ lineHeight })} />
            <Stepper name={t("reader.Margin")} value={draft()!.margin} min={0} max={40} step={2} change={margin => update({ margin })} />
            <Stepper name={t("reader.Width")} value={draft()!.wideColumns} unit=" em" min={24} max={70} step={2}
              change={wideColumns => update({ wideColumns })} />
            <Text>{t("reader.TextColor")}</Text>
            <Input class="min-h-11" accessibilityLabel={t("reader.TextColor")} placeholder={t("reader.ColorHint")} value={draft()!.foreground}
              autoCapitalize="none" autoCorrect={false} onChange={({ value }) => update({ foreground: value.trim() })} />
            <Text>{t("reader.Background")}</Text>
            <Input class="min-h-11" accessibilityLabel={t("reader.Background")} placeholder={t("reader.ColorHint")} value={draft()!.background}
              autoCapitalize="none" autoCorrect={false} onChange={({ value }) => update({ background: value.trim() })} />
          </Scroll>
          <If when={error()}><Text>{error()}</Text></If>
        </If>
      </ReaderSheet>
    </>
  );
}
