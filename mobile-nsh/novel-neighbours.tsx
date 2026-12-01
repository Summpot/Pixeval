import { t } from "nsh/i18n";
import {signal, View} from "nsh";
import { AppButton, IconButton } from "./ui/button";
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
    <IconButton icon="layers" testID="novel-neighbours-trigger" accessibilityLabel={t("reader.Switch")} disabled={props.busy}
      onPress={async () => { inline.set(await mode); open.set(true); }}/>
    <ReaderSheet inline={inline()} open={open()} change={value => open.set(value)} closed={finish} name={t("reader.Neighbours")} padding={12}>
      <View class="gap-1 pb-2">
        <Each of={props.entries}>{item => <AppButton variant="outline" label={item().label} disabled={item().disabled} onPress={() => {
          pending = item(); open.set(false); if (inline()) finish();
        }}/>}</Each>
        <AppButton variant="ghost" label={t("files.Close")} onPress={() => open.set(false)}/>
      </View>
    </ReaderSheet>
  </>;
}
