import { cleanup, computed, type JSX, Overlay, safeArea, Scroll, Text, View, windowSize } from "nsh";
import { Sheet } from "nsh/base";
import { t } from "nsh/i18n";
import { AppButton, IconButton } from "./button";
import { Icon } from "./icon";

export function BottomSheet(props: {
  title: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onClose?: () => void;
  activityAttached?: boolean;
  testID?: string;
  children?: JSX.Element;
  footer?: JSX.Element;
}) {
  const panel = "rounded-t-2xl bg-card px-4 pt-2";
  const backdrop = { backgroundColor: "rgba(0,0,0,0.50)", backdropFilter: "blur(3px)" };
  const insets = () => ({ paddingBottom: safeArea().bottom + 8, maxHeight: windowSize().height - safeArea().top - 16 });
  const contents = () => <>
      <If when={props.activityAttached} else={<View class="h-1 w-10 self-center rounded-full bg-muted-foreground"/>}>
        <View class="h-5 items-center justify-center" onPanEnd={({translation,cancelled}) => {
          if (!cancelled && translation.y > 32 && translation.y > Math.abs(translation.x)) props.onOpenChange(false);
        }}><View class="h-1 w-10 rounded-full bg-muted-foreground"/></View>
      </If>
      <View class="min-h-11 flex-row items-center gap-2">
        <Text class="flex-1 text-lg font-semibold text-card-foreground">{props.title}</Text>
        <IconButton icon="close" accessibilityLabel={t("reader.ClosePanel", { name: props.title })}
          onPress={() => props.onOpenChange(false)} />
      </View>
      <Scroll keyboardShouldPersistTaps="handled" style={{ flexShrink: 1 }} contentStyle={{ paddingVertical: 8, gap: 8 }}>
        {props.children}
      </Scroll>
      {props.footer}
    </>;
  function NativeSheet() {
    // Keep the controller after its first presentation so NSH can finish dismissals and handle reopenings.
    const hasOpened = computed<boolean>(previous => previous === true || props.open);
    return <If when={hasOpened()}>
      <Sheet open={props.open} side="bottom" closeOnSwipe testID={props.testID} accessibilityLabel={props.title}
        onOpenChange={({ open }) => props.onOpenChange(open)} onClose={() => props.onClose?.()}
        backdropStyle={backdrop} popupClass={panel} popupStyle={insets()}>
        {contents()}
      </Sheet>
    </If>;
  }
  return <If when={props.activityAttached} else={<NativeSheet/>}>
    <If when={props.open}>{() => {
      cleanup(() => props.onClose?.());
      return <Overlay class="inset-0 justify-end" onCancel={() => props.onOpenChange(false)}>
      <View role="button" class="absolute inset-0" style={backdrop}
        accessibilityLabel={t("reader.ClosePanel", { name: props.title })} onPress={() => props.onOpenChange(false)}/>
      <View class={panel} style={insets()} testID={props.testID} accessibilityLabel={props.title}>
        {contents()}
      </View>
      </Overlay>;
    }}</If>
  </If>;
}

export function PickerTrigger(props: {
  label: string;
  value?: string;
  onPress: () => void;
  disabled?: boolean;
  testID?: string;
  accessibilityLabel?: string;
}) {
  return (
    <AppButton variant="outline" testID={props.testID} disabled={props.disabled} onPress={props.onPress}
      accessibilityLabel={props.accessibilityLabel ?? [props.label, props.value].filter(Boolean).join(" · ")}>
      <View class="flex-1 flex-row items-center gap-2">
        <View class="flex-1">
          <Text class="text-foreground">{props.label}</Text>
          <If when={props.value}><Text class="text-sm text-muted-foreground">{props.value}</Text></If>
        </View>
        <Icon name="chevron-down" size={18} />
      </View>
    </AppButton>
  );
}
