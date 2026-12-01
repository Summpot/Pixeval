import { t } from "nsh/i18n";
import { PanResponder, platform, Text, token, View } from "nsh";
import { MenuButton } from "nsh/base";
import { AppButton } from "./ui/button";
import { Chip } from "./ui/chip";
import { Icon } from "./ui/icon";

type EditorItem = {id: string; label: string; checked?: boolean};

export function EditorActions(props: {
  title: string; name: string; subtitle?: string; items: EditorItem[];
  open: boolean; toggle: () => void; choose: (id: string) => void;
  move?: (steps: number) => void; dragID?: string;
}) {
  let rowHeight = 52;
  const drag = PanResponder.create({
    onStartShouldSetPanResponder: () => !!props.move,
    onPanResponderRelease: (_, gesture) => props.move?.(Math.round(gesture.dy / rowHeight)),
  });
  const contents = () => <>
    <View class="flex-1 gap-1">
      <Text class="font-semibold text-card-foreground">{props.title}</Text>
      <If when={props.subtitle}><Text class="text-sm text-muted-foreground" style={{ numberOfLines: 2 }}>{props.subtitle}</Text></If>
    </View>
    <Icon name="more" size={20} color={token("muted-foreground")}/>
  </>;
  return <View class="gap-1">
    <View class="flex-row items-center" onLayout={({bounds}) => { rowHeight = Math.max(44, bounds.size.height); }}>
      <If when={props.move}>
        <View {...drag.panHandlers} testID={props.dragID} class="size-11 items-center justify-center"
          accessibilityLabel={t("home.Drag")}>
          <Icon name="grip" size={22} color={token("muted-foreground")}/>
        </View>
      </If>
      <If when={platform.os === "android"} else={
        <MenuButton class="min-h-11 flex-1 flex-row items-center gap-2 rounded-xl px-3 py-2 active:bg-muted"
          accessibilityLabel={props.name} items={props.items} onSelect={({id}) => props.choose(id)}>{contents()}</MenuButton>
      }>
        <AppButton class="flex-1 justify-start px-3 py-2" variant="ghost" accessibilityLabel={props.name}
          accessibilityState={{expanded: props.open}} onPress={props.toggle}>{contents()}</AppButton>
      </If>
    </View>
    <If when={platform.os === "android" && props.open}>
      <View class="mx-1 mb-2 flex-row flex-wrap gap-2 rounded-xl bg-secondary p-2" android={{elevation: 2}}
        style={{boxShadow: platform.os === "android" ? "none" : "0px 2px 5px #14223624"}}>
        <Each of={props.items} key={item => item.id}>{item =>
          <Chip label={item().label} selected={item().checked} onPress={() => props.choose(item().id)}/>
        }</Each>
      </View>
    </If>
  </View>;
}
