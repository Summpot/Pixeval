import { type JSX, safeArea, Scroll, Text, View, windowSize } from "nsh";
import { Sheet } from "nsh/base";
import { t } from "nsh/i18n";
import { AppButton, IconButton } from "./button";
import { Icon } from "./icon";

export function BottomSheet(props: {
  title: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onClose?: () => void;
  testID?: string;
  children?: JSX.Element;
  footer?: JSX.Element;
}) {
  return (
    <Sheet open={props.open} side="bottom" closeOnSwipe
      testID={props.testID} accessibilityLabel={props.title}
      onOpenChange={({ open }) => props.onOpenChange(open)} onClose={() => props.onClose?.()}
      backdropStyle={{ backgroundColor: "rgba(0,0,0,0.50)" }}
      popupClass="rounded-t-2xl bg-card px-4 pt-2"
      popupStyle={{ paddingBottom: safeArea().bottom + 8, maxHeight: windowSize().height - safeArea().top - 16 }}>
      <View class="h-1 w-10 self-center rounded-full bg-muted-foreground" />
      <View class="min-h-11 flex-row items-center gap-2">
        <Text class="flex-1 text-lg font-semibold text-card-foreground">{props.title}</Text>
        <IconButton icon="close" accessibilityLabel={t("reader.ClosePanel", { name: props.title })}
          onPress={() => props.onOpenChange(false)} />
      </View>
      <Scroll keyboardShouldPersistTaps="handled" style={{ flexShrink: 1 }} contentStyle={{ paddingVertical: 8, gap: 8 }}>
        {props.children}
      </Scroll>
      {props.footer}
    </Sheet>
  );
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
