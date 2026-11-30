import { platform, Text, View } from "nsh";
import { Button, MenuButton } from "nsh/base";

/** Keeps editing commands reachable by Tab and Enter in the Android activity. */
export function EditorActions(props: {
  title: string; name: string; items: {id: string; label: string; checked?: boolean}[];
  open: boolean; toggle: () => void; choose: (id: string) => void;
}) {
  if (platform.os !== "android") {
    return <MenuButton class="min-h-11" accessibilityLabel={props.name} items={props.items}
      onSelect={({id}) => props.choose(id)}><Text>{props.title}</Text></MenuButton>;
  }
  return <View>
    <Button class="min-h-11" accessibilityLabel={props.name} accessibilityState={{expanded: props.open}}
      onPress={props.toggle}><Text>{props.title}</Text></Button>
    <If when={props.open}><View class="flex-row flex-wrap gap-2">
      <Each of={props.items} key={item => item.id}>{item =>
        <Button class="min-h-11" accessibilityState={{selected: item().checked}}
          onPress={() => props.choose(item().id)}><Text>{item().label}</Text></Button>
      }</Each>
    </View></If>
  </View>;
}
