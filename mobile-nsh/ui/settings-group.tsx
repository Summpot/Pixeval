import { type JSX, split, Text, token } from "nsh";
import { MenuButton, type MenuButtonProps } from "nsh/base";
import { Icon } from "./icon";
import { Card, SectionHeader } from "./surface";

export function SettingGroup(props: { title: string; children: JSX.Element; testID?: string }) {
  return <Card testID={props.testID}><SectionHeader title={props.title} />{props.children}</Card>;
}

export function SettingMenu(props: Pick<MenuButtonProps, "items" | "onSelect" | "disabled" | "accessibilityLabel" | "testID"> & { label: string }) {
  const [own, menu] = split(props, ["label", "accessibilityLabel"]);
  return <MenuButton {...menu} accessibilityLabel={own.accessibilityLabel ?? own.label}
    class="min-h-[46px] min-w-[46px] flex-row items-center gap-2 rounded-xl border border-input bg-field px-3 py-2 disabled:opacity-40">
    <Text class="flex-1 text-foreground">{own.label}</Text>
    <Icon name="chevron-down" size={18} color={token("muted-foreground")} />
  </MenuButton>;
}
