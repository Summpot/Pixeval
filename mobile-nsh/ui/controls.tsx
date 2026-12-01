import { type JSX, Text, token, View, type ViewStyle } from "nsh";
import { Progress, Switch, Tab, Tabs } from "nsh/base";
import { Icon, type IconName } from "./icon";

export function SegmentedControl<T extends string>(props: {
  value: T;
  options: readonly { value: T; label: string; disabled?: boolean; testID?: string }[];
  onChange: (value: T) => void;
  accessibilityLabel?: string;
  testID?: string;
}) {
  return (
    <Tabs orientation="horizontal" class="flex-row rounded-xl bg-muted p-1"
      indicatorClass="inset-y-1 rounded-lg bg-primary"
      accessibilityLabel={props.accessibilityLabel} testID={props.testID}>
      <Each of={props.options}>{option => (
        <Tab class="min-h-11 min-w-11 flex-1 items-center justify-center rounded-lg px-1 active:opacity-75 disabled:opacity-40"
          testID={option().testID} accessibilityLabel={option().label}
          selected={props.value === option().value} disabled={option().disabled}
          onPress={() => { if (props.value !== option().value) props.onChange(option().value); }}>
          <Text style={{ textAlign: "center" }} class={props.value === option().value
            ? "font-semibold text-primary-foreground" : "text-muted-foreground"}>{option().label}</Text>
        </Tab>
      )}</Each>
    </Tabs>
  );
}

export function SettingSwitchRow(props: {
  label: string;
  description?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  testID?: string;
}) {
  return (
    <Switch checked={props.checked} disabled={props.disabled} testID={props.testID}
      accessibilityLabel={props.label} accessibilityHint={props.description}
      onChange={({ checked }) => props.onChange(checked)}
      class="min-h-11 flex-row-reverse items-center gap-3 rounded-lg bg-card px-3 py-2 active:opacity-75 disabled:opacity-40"
      trackStyle={{ width: 46, height: 26, borderRadius: 13, flexShrink: 0,
        backgroundColor: token(props.checked ? "primary" : "muted-foreground") }}
      thumbStyle={{ width: 20, height: 20, borderRadius: 10, position: "absolute", top: 3,
        left: props.checked ? 23 : 3, backgroundColor: token(props.checked ? "primary-foreground" : "muted") }}>
      <View class="flex-1 gap-1">
        <Text class="font-medium text-card-foreground">{props.label}</Text>
        <If when={props.description}><Text class="text-sm text-muted-foreground">{props.description}</Text></If>
      </View>
    </Switch>
  );
}

export function ProgressBar(props: {
  label: string;
  value: number;
  max?: number;
  indeterminate?: boolean;
  testID?: string;
}) {
  const max = () => props.max ?? 100;
  const unknown = () => props.indeterminate || !Number.isFinite(props.value) || !Number.isFinite(max()) || max() <= 0;
  return (
    <Progress accessibilityLabel={props.label} testID={props.testID}
      value={unknown() ? 0 : Math.min(100, Math.max(0, props.value / max() * 100))}
      indeterminate={unknown()} trackClass="h-2 overflow-hidden rounded-full bg-muted"
      indicatorClass={unknown() ? "h-full w-1/3 self-center rounded-full bg-primary" : "h-full rounded-full bg-primary"} />
  );
}

export function EmptyState(props: {
  title: string;
  description?: string;
  icon?: IconName;
  action?: JSX.Element;
  testID?: string;
}) {
  return (
    <View testID={props.testID} class="items-center justify-center gap-2 rounded-xl bg-card px-4 py-6">
      <View class="size-11 items-center justify-center rounded-full bg-secondary">
        <Icon name={props.icon ?? "folder"} color={token("secondary-foreground")} />
      </View>
      <Text class="text-center text-lg font-semibold text-card-foreground">{props.title}</Text>
      <If when={props.description}><Text class="text-center text-muted-foreground">{props.description}</Text></If>
      {props.action}
    </View>
  );
}

type BannerProps = { message: string; action?: JSX.Element; testID?: string };

function Banner(props: BannerProps & { error?: boolean }) {
  return (
    <View class={props.error ? "gap-1 rounded-xl border border-destructive bg-card p-3" : "gap-1 rounded-xl bg-secondary p-3"}
      testID={props.testID}>
      <View class="flex-row items-center gap-2">
        <Icon name={props.error ? "alert" : "info"} size={20}
          color={token(props.error ? "destructive" : "secondary-foreground")} />
        <Text class={props.error ? "flex-1 text-card-foreground" : "flex-1 text-secondary-foreground"}>{props.message}</Text>
      </View>
      {props.action}
    </View>
  );
}

export function ErrorBanner(props: BannerProps) {
  return <Banner error message={props.message} action={props.action} testID={props.testID} />;
}

export function NoticeBar(props: BannerProps) {
  return <Banner message={props.message} action={props.action} testID={props.testID} />;
}

export function Skeleton(props: { width?: ViewStyle["width"]; height?: number; testID?: string }) {
  return <View testID={props.testID} class="rounded-lg bg-muted"
    style={{ width: props.width ?? "100%", height: props.height ?? 16 }} />;
}
