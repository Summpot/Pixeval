import { split, Text, token, View, type ViewProps } from "nsh";
import { Button } from "nsh/base";
import { Icon, type IconName } from "./icon";

export interface ChipProps {
  label: string;
  icon?: IconName;
  selected?: boolean;
  disabled?: boolean;
  onPress?: () => void;
  accessibilityLabel?: string;
  testID?: string;
}

type RemoveAction = { onRemove: () => void; removeLabel: string } | { onRemove?: undefined; removeLabel?: undefined };

function ChipContents(props: ChipProps) {
  const ink = () => props.selected ? token("accent-foreground") : token("card-foreground");
  return <>
    <If when={props.icon || props.selected}><Icon name={props.icon ?? "check"} size={16} color={ink()}/></If>
    <Text class="shrink text-sm font-medium" style={{color: ink()}}>{props.label}</Text>
  </>;
}

export function Chip(props: ChipProps & RemoveAction) {
  const contentClass = "min-w-11 min-h-11 flex-row gap-1 items-center justify-center px-3 py-1";
  return <View class={"flex-row items-center max-w-full self-start rounded-full border overflow-hidden " +
    (props.selected ? "bg-accent border-primary" : "bg-card border-input")}>
    <If when={props.onPress} else={
      <View class={contentClass} testID={props.testID} accessibilityLabel={props.accessibilityLabel}>
        <ChipContents {...props}/>
      </View>
    }>
      <Button class={contentClass + " active:opacity-75 disabled:opacity-40"} selected={props.selected}
        disabled={props.disabled} testID={props.testID} accessibilityLabel={props.accessibilityLabel ?? props.label} onPress={props.onPress}>
        <ChipContents {...props}/>
      </Button>
    </If>
    <If when={props.onRemove}>
      <Button class="min-w-11 min-h-11 items-center justify-center border-l border-input active:opacity-75 disabled:opacity-40"
        accessibilityLabel={props.removeLabel} onPress={props.onRemove} disabled={props.disabled}>
        <Icon name="close" size={16} color={props.selected ? token("accent-foreground") : token("card-foreground")}/>
      </Button>
    </If>
  </View>;
}

const tones = {
  neutral: ["bg-muted", "text-muted-foreground"],
  primary: ["bg-primary", "text-primary-foreground"],
  success: ["bg-success", "text-success-foreground"],
  warning: ["bg-warning", "text-warning-foreground"],
  danger: ["bg-destructive", "text-destructive-foreground"],
} as const;

export function Badge(props: Omit<ViewProps, "children"> & { label: string; tone?: keyof typeof tones }) {
  const [own, view] = split(props, ["label", "tone", "class"]);
  const palette = () => tones[own.tone ?? "neutral"];
  return <View {...view} class={`self-start rounded-full px-2 py-1 ${palette()[0]} ${own.class ?? ""}`}>
    <Text class={`text-xs font-semibold ${palette()[1]}`}>{own.label}</Text>
  </View>;
}
