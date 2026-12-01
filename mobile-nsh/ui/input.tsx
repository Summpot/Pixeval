import { split, Text, token, View } from "nsh";
import { Input, type InputProps } from "nsh/base";
import { IconButton } from "./button";
import { Icon } from "./icon";

export function TextField(props: InputProps & { label?: string; error?: string }) {
  const [own, input] = split(props, ["label", "error", "class", "accessibilityLabel", "style"]);
  return <View class={`gap-1 ${own.class ?? ""}`}>
    <If when={own.label}><Text class="text-sm font-medium text-foreground">{own.label}</Text></If>
    <Input {...input} accessibilityLabel={own.accessibilityLabel ?? own.label ?? props.placeholder}
      style={[{ placeholderColor: token("muted-foreground") }, ...(Array.isArray(own.style) ? own.style : [own.style])]}
      class={"min-h-11 px-3 py-2 rounded-xl border bg-field text-foreground disabled:opacity-40 " +
        (own.error ? "border-destructive" : "border-input focus:border-primary")}/>
    <If when={own.error}>
      <Text class="text-sm text-destructive" accessibilityLiveRegion="polite">{own.error}</Text>
    </If>
  </View>;
}

export function SearchBar(props: InputProps & { clearLabel: string; onClear: () => void }) {
  const [own, input] = split(props, ["class", "clearLabel", "onClear", "returnKeyType", "style"]);
  return <View class={`min-h-11 flex-row items-center gap-1 px-2 rounded-full border border-input bg-field focus-within:border-primary ${own.class ?? ""}`}>
    <Icon name="search" size={20} color={token("muted-foreground")}/>
    <Input {...input} class="min-h-11 flex-1 px-1 py-2 bg-transparent text-foreground"
      style={[{ placeholderColor: token("muted-foreground") }, ...(Array.isArray(own.style) ? own.style : [own.style])]}
      returnKeyType={own.returnKeyType ?? "search"}/>
    <If when={props.value}>
      <IconButton icon="close" accessibilityLabel={own.clearLabel} onPress={own.onClear} disabled={props.disabled}/>
    </If>
  </View>;
}
