import { type JSX, pixelRatio, type ScrollProps, split, Text, token, View, type ViewProps } from "nsh";
import { Button, type ButtonProps } from "nsh/base";
import { AppButton } from "./button";
import { Icon, type IconName } from "./icon";

export type TabScrollProps = Pick<ScrollProps, "contentOffset" | "onScroll">;

/** Keep a tab's offset while its presentation is unmounted. */
export function TabPresentation(props: { visible: boolean; children: (scroll: TabScrollProps) => JSX.Element }) {
  let y = 0;
  return <If when={props.visible}>{() => props.children({
    contentOffset: { y },
    onScroll: ({ offset }) => { y = offset.y; },
  })}</If>;
}

export function Card(props: ViewProps) {
  const [own, view] = split(props, ["class", "children"]);
  return <View {...view} class={`bg-card rounded-2xl border border-border p-4 gap-3 ${own.class ?? ""}`}>{own.children}</View>;
}

export function SectionHeader(props: {
  title: string; subtitle?: string; actionLabel?: string; onAction?: () => void;
}) {
  // A supplied prop can be a getter whose value changes after mount.
  if (!("subtitle" in props) && !("actionLabel" in props) && !("onAction" in props)) {
    return <Text role="header" class="w-full text-lg font-semibold text-card-foreground">{props.title}</Text>;
  }
  return <View class="flex-row flex-wrap items-center gap-2">
    <View class="flex-1 gap-1">
      <Text role="header" class="text-lg font-semibold text-card-foreground">{props.title}</Text>
      <If when={props.subtitle}><Text class="text-sm text-muted-foreground">{props.subtitle}</Text></If>
    </View>
    <If when={props.actionLabel && props.onAction}>
      <AppButton variant="ghost" size="sm" label={props.actionLabel} onPress={props.onAction}/>
    </If>
  </View>;
}

export function GroupedList(props: ViewProps) {
  const [own, view] = split(props, ["class", "children"]);
  return <View {...view} class={`bg-card rounded-2xl border border-border overflow-hidden ${own.class ?? ""}`}>{own.children}</View>;
}

export function Divider(props: ViewProps) {
  const [own, view] = split(props, ["class", "style"]);
  return <View importantForAccessibility="no" {...view} class={`bg-border ${own.class ?? ""}`}
    style={[{ height: 1 / pixelRatio() }, ...(Array.isArray(own.style) ? own.style : [own.style])]}/>;
}

export interface ListRowProps {
  title: string;
  subtitle?: string;
  icon?: IconName;
  value?: string;
  badge?: JSX.Element;
  onPress?: () => void;
  disabled?: boolean;
  accessibilityLabel?: string;
  accessibilityState?: ButtonProps["accessibilityState"];
  testID?: string;
  divider?: boolean;
}

function RowContents(props: ListRowProps) {
  const title = "subtitle" in props
    ? <View class="flex-1 gap-1">
        <Text class="text-base font-medium text-card-foreground">{props.title}</Text>
        <If when={props.subtitle}><Text class="text-sm text-muted-foreground">{props.subtitle}</Text></If>
      </View>
    : <Text class="flex-1 text-base font-medium text-card-foreground">{props.title}</Text>;
  return <>
    <If when={props.icon}><Icon name={props.icon!} size={21} color={token("primary")}/></If>
    {title}
    <If when={props.value}><Text class="shrink text-sm text-muted-foreground">{props.value}</Text></If>
    {props.badge}
    <If when={props.onPress}><Icon name="chevron-right" size={18} color={token("muted-foreground")}/></If>
  </>;
}

export function ListRow(props: ListRowProps) {
  const rowClass = "min-h-11 px-4 py-3 flex-row items-center gap-3";
  return <View>
    <If when={props.onPress} else={
      <View class={rowClass} testID={props.testID} accessibilityLabel={props.accessibilityLabel}>
        <RowContents {...props}/>
      </View>
    }>
      <Button class={rowClass + " active:bg-muted disabled:opacity-40"} testID={props.testID}
        accessibilityLabel={props.accessibilityLabel ?? [props.title, props.subtitle, props.value].filter(Boolean).join(" · ")}
        accessibilityState={props.accessibilityState} onPress={props.onPress} disabled={props.disabled}>
        <RowContents {...props}/>
      </Button>
    </If>
    <If when={props.divider !== false}><Divider class="mx-4"/></If>
  </View>;
}

// Flat sibling rows are used only in the gapless groups on the guest and center screens.
export function DestinationRow(props: {
  title: string; icon: IconName; testID?: string; divider?: boolean; onPress: () => void;
}) {
  return <>
    <Button class="min-h-11 px-4 py-3 flex-row items-center gap-3 active:bg-muted disabled:opacity-40"
      testID={props.testID} accessibilityLabel={props.title} onPress={props.onPress}>
      <Icon name={props.icon} size={21} color={token("primary")}/>
      <Text class="flex-1 text-base font-medium text-card-foreground">{props.title}</Text>
      <Icon name="chevron-right" size={18} color={token("muted-foreground")}/>
    </Button>
    <If when={props.divider !== false}><Divider class="mx-4"/></If>
  </>;
}
