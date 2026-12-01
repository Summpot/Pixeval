import { reduceMotion, split, Text, token, View } from "nsh";
import { Button, type ButtonProps } from "nsh/base";
import { Icon, type IconName } from "./icon";

export type ButtonVariant = "primary" | "secondary" | "tonal" | "outline" | "ghost" | "destructive";
export type ButtonSize = "sm" | "md" | "lg";

const variants = {
  primary: { surface: "bg-primary", ink: "primary-foreground" },
  secondary: { surface: "bg-secondary", ink: "secondary-foreground" },
  tonal: { surface: "bg-accent", ink: "accent-foreground" },
  outline: { surface: "border border-input bg-card", ink: "card-foreground" },
  ghost: { surface: "bg-transparent", ink: "foreground" },
  destructive: { surface: "bg-destructive", ink: "destructive-foreground" },
} as const;
const sizes = {
  sm: "min-h-11 px-2 py-1",
  md: "min-h-11 px-4 py-2",
  lg: "min-h-12 px-5 py-3",
} as const;
const buttonClass = "min-w-11 flex-row items-center justify-center gap-2 rounded-xl active:opacity-75 disabled:opacity-40";

export interface AppButtonProps extends ButtonProps {
  label?: string;
  icon?: IconName;
  variant?: ButtonVariant;
  size?: ButtonSize;
  loading?: boolean;
}

export function AppButton(props: AppButtonProps) {
  const [own, button] = split(props, ["label", "icon", "variant", "size", "loading", "class", "busy", "disabled", "accessibilityLabel", "children"]);
  const look = () => variants[own.variant ?? "secondary"];
  const ink = () => token(look().ink);
  return <Button {...button}
    class={`${buttonClass} ${sizes[own.size ?? "md"]} ${look().surface} ${own.class ?? ""}`}
    accessibilityLabel={own.accessibilityLabel ?? own.label}
    busy={own.busy || own.loading} disabled={own.disabled || own.loading}>
    <If when={own.loading}>
      <View importantForAccessibility="no" style={{
        width: 18, height: 18, borderWidth: 2, borderRadius: 9,
        borderColor: ink(), borderTopColor: "transparent",
        animationName: reduceMotion() ? "none" : "spin", animationDuration: 800,
        animationTimingFunction: "linear", animationIterationCount: "infinite",
      }}/>
    </If>
    <If when={own.icon && !own.loading}><Icon name={own.icon!} size={20} color={ink()}/></If>
    <If when={own.label}><Text class="shrink font-semibold text-center" style={{color: ink()}}>{own.label}</Text></If>
    {own.children}
  </Button>;
}

export function IconButton(props: Omit<AppButtonProps, "label" | "children"> & { icon: IconName; accessibilityLabel: string }) {
  const [own, button] = split(props, ["class", "variant"]);
  return <AppButton {...button} variant={own.variant ?? "ghost"} class={`min-h-11 min-w-11 px-2 py-2 ${own.class ?? ""}`}/>;
}
