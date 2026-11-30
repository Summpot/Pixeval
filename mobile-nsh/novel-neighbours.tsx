import {signal, Text, View} from "nsh";
import {Button} from "nsh/base";
import {Novel} from "pixeval/reader";
import {ReaderSheet} from "./reader-sheet";

export type NeighbourChoice = {id: string; label: string; disabled: boolean; uid: string; work: string; offline: boolean};

export function NovelNeighbours(props: {entries: NeighbourChoice[]; busy: boolean; choose: (target: NeighbourChoice) => void}) {
  const open = signal(false), inline = signal(false);
  const mode = Novel.useActivityPanels();
  let pending: NeighbourChoice | undefined;
  function finish() {
    const target = pending;
    pending = undefined;
    if (target) props.choose(target);
  }
  return <>
    <Button class="min-h-11" accessibilityLabel="切换前后篇" disabled={props.busy}
      onPress={async () => { inline.set(await mode); open.set(true); }}>
      <Text>{props.busy ? "载入中" : "换篇"}</Text></Button>
    <ReaderSheet inline={inline()} open={open()} change={value => open.set(value)} closed={finish} name="小说前后篇" padding={12}>
      <View class="gap-1 pb-2">
        <Each of={props.entries}>{item => <Button class="min-h-11" disabled={item().disabled} onPress={() => {
          pending = item(); open.set(false); if (inline()) finish();
        }}><Text>{item().label}</Text></Button>}</Each>
        <Button class="min-h-11" onPress={() => open.set(false)}><Text>关闭</Text></Button>
      </View>
    </ReaderSheet>
  </>;
}
