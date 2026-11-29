import { cleanup, signal, Text, View, type ViewRef } from "nsh";
import { Button } from "nsh/base";
import { Share } from "nsh-extra";

export function ShareFile(props: { title: string; file: string }) {
  const available = signal(false);
  const busy = signal(false);
  const error = signal("");
  let anchor: ViewRef | undefined;
  let active = true;
  cleanup(() => { active = false; });
  void Share.available().then((value) => { if (active) available.set(value); });

  async function share() {
    if (busy()) return;
    busy.set(true);
    error.set("");
    try {
      await Share.show({ title: props.title, files: [props.file], anchor });
    } catch (failure) {
      if (active) error.set((failure as { code?: string })?.code === "ENOENT"
        ? "作品文件已移除或移动，请刷新作品流"
        : `无法分享：${failure instanceof Error ? failure.message : String(failure)}`);
    } finally {
      if (active) busy.set(false);
    }
  }
  return (
    <If when={available()}>
      <View ref={anchor}>
        <Button class="min-h-11 min-w-20 items-center justify-center" disabled={busy()} onPress={share}>
          <Text>分享原图</Text>
        </Button>
        <If when={error()}><Text>{error()}</Text></If>
      </View>
    </If>
  );
}
