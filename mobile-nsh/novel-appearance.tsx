import { t } from "nsh/i18n";
import { cleanup, colorScheme, signal, Text, token, View } from "nsh";
import { Slider } from "nsh/base";
import { Novel } from "pixeval/reader";
import { AppButton, IconButton } from "./ui/button";
import { Chip } from "./ui/chip";
import { ErrorBanner } from "./ui/controls";
import { Icon } from "./ui/icon";
import { TextField } from "./ui/input";
import { BottomSheet, PickerTrigger } from "./ui/sheet";

type Appearance = Awaited<ReturnType<typeof Novel.appearance>>;
const themes = () => [
  { id: "system", label: t("reader.System"), ink: colorScheme() === "dark" ? "#eeeeee" : "#202020", paper: colorScheme() === "dark" ? "#242424" : "#ffffff" },
  { id: "light", label: t("reader.Light"), ink: "#202020", paper: "#ffffff" },
  { id: "sepia", label: t("reader.Sepia"), ink: "#423a2e", paper: "#f2e9cf" },
  { id: "dark", label: t("reader.Dark"), ink: "#dedede", paper: "#242424" },
  { id: "black", label: t("reader.Black"), ink: "#eeeeee", paper: "#000000" },
];
const fonts = () => [
  { id: "serif", label: t("reader.Serif") }, { id: "sans-serif", label: t("reader.Sans") },
  { id: "system-ui", label: t("reader.SystemFont") }, { id: "noto-sans-sc", label: t("reader.BundledFont") },
];

function RangeSetting(props: {
  id: string; label: string; value: number; unit?: string; min: number; max: number; step: number; change: (n: number) => void;
}) {
  return <View class="gap-1">
    <View class="flex-row flex-wrap items-center justify-between gap-2">
      <Text class="font-medium text-card-foreground">{props.label}</Text>
      <Text testID={"novel-value-" + props.id} class="text-muted-foreground">{String(props.value) + (props.unit ?? "")}</Text>
    </View>
    <Slider testID={"novel-range-" + props.id} accessibilityLabel={props.label}
      accessibilityValue={{min: props.min, max: props.max, now: props.value, text: String(props.value) + (props.unit ?? "")}}
      min={props.min} max={props.max} step={props.step} value={props.value}
      onChange={({value}) => props.change(Number(value))}
      class="min-h-11 justify-center" trackClass="h-11 justify-center px-2" indicatorClass="h-2 rounded-full bg-muted"
      rangeClass="h-full rounded-full bg-primary" thumbClass="size-5 rounded-full bg-primary"/>
  </View>;
}

export function NovelAppearanceSettings() {
  const open = signal(false);
  const inline = signal(false), fontOpen = signal(false);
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
      if (active) { draft.set(value); inline.set(activity); fontOpen.set(false); open.set(true); }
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
  return <>
    <IconButton icon="settings" testID="novel-appearance-trigger" accessibilityLabel={t("reader.OpenAppearance")}
      disabled={busy()} onPress={show}/>
    <If when={!open() && error()}><ErrorBanner message={error()}/></If>
    <BottomSheet testID="novel-appearance" activityAttached={inline()} title={t("reader.Appearance")} open={open()}
      onOpenChange={value => open.set(value)}
      footer={<View class="flex-row gap-2 pt-2">
        <AppButton class="flex-1" variant="outline" label={t("files.Cancel")} onPress={() => open.set(false)}/>
        <AppButton class="flex-1" variant="primary" label={t("reader.Apply")} disabled={busy()} onPress={save}/>
      </View>}>
      <If when={draft()}><View class="gap-3">
        <Text role="header" class="font-semibold text-card-foreground">
          {t("reader.Theme", {value:themes().find(item => item.id === draft()!.theme)?.label ?? draft()!.theme})}
        </Text>
        <View class="flex-row flex-wrap gap-2">
          <Each of={themes()}>{theme => <AppButton variant="outline" testID={"reader-theme-" + theme().id}
            selected={draft()!.theme === theme().id} accessibilityLabel={theme().label}
            class="min-h-16 min-w-20 flex-col items-start gap-1 rounded-xl px-3 py-2" style={{backgroundColor: theme().paper, borderWidth: draft()!.theme === theme().id ? 2 : 1,
              borderColor: token(draft()!.theme === theme().id ? "primary" : "input")}}
            onPress={() => update({theme: theme().id, foreground: "", background: ""})}>
            <View class="flex-row items-center gap-2"><Text class="text-xl font-semibold" style={{color:theme().ink}}>{t("novelUi.TypeSample")}</Text>
              <If when={draft()!.theme === theme().id}><Icon name="check" size={18} color={theme().ink}/></If>
            </View>
            <Text class="shrink font-semibold" style={{color:theme().ink}}>{theme().label}</Text>
          </AppButton>}</Each>
        </View>
        <PickerTrigger testID="novel-font-picker" label={t("reader.ChooseFont")}
          value={fonts().find(font => font.id === draft()!.font)?.label}
          accessibilityLabel={t("reader.ChooseFont")} onPress={() => fontOpen.set(!fontOpen())}/>
        <If when={fontOpen()}><View class="flex-row flex-wrap gap-2">
          <Each of={fonts()}>{font => <Chip label={font().label} selected={draft()!.font === font().id}
            onPress={() => { update({font:font().id}); fontOpen.set(false); }}/>
          }</Each>
        </View></If>
        <RangeSetting id="size" label={t("reader.Size")} value={draft()!.size} min={12} max={36} step={2} change={size => update({size})}/>
        <RangeSetting id="height" label={t("reader.Height")} value={draft()!.lineHeight} unit="%" min={100} max={260} step={10}
          change={lineHeight => update({lineHeight})}/>
        <RangeSetting id="margin" label={t("reader.Margin")} value={draft()!.margin} min={0} max={40} step={2} change={margin => update({margin})}/>
        <Text role="header" class="font-semibold text-card-foreground">{t("reader.Weight")}</Text>
        <View class="flex-row flex-wrap gap-2"><Each of={[300,400,500,600,700,800]}>{weight =>
          <Chip label={String(weight())} selected={draft()!.weight === weight()} onPress={() => update({weight:weight()})}/>
        }</Each></View>
        <RangeSetting id="width" label={t("reader.Width")} value={draft()!.wideColumns} unit=" em" min={24} max={70} step={2}
          change={wideColumns => update({wideColumns})}/>
        <TextField label={t("reader.TextColor")} placeholder={t("reader.ColorHint")} value={draft()!.foreground}
          autoCapitalize="none" autoCorrect={false} onChange={({value}) => update({foreground:value.trim()})}/>
        <TextField label={t("reader.Background")} placeholder={t("reader.ColorHint")} value={draft()!.background}
          autoCapitalize="none" autoCorrect={false} onChange={({value}) => update({background:value.trim()})}/>
        <If when={error()}><ErrorBanner message={error()}/></If>
      </View></If>
    </BottomSheet>
  </>;
}
