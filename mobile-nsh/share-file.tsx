import { cleanup, signal, Text, View, type ViewRef } from "nsh";
import { AlertDialog, Button } from "nsh/base";
import { Share } from "nsh-extra";

export function ShareFile(props: { title: string; file: () => string | Promise<string>; label: string }) {
  const available = signal(false);
  const busy = signal(false);
  let anchor: ViewRef | undefined;
  let active = true;
  cleanup(() => { active = false; });
  void Share.available().then((value) => { if (active) available.set(value); });

  async function share() {
    if (busy()) return;
    busy.set(true);
    try {
      const title = props.title;
      const file = await props.file();
      if (active) await Share.show({ title, files: [file], anchor });
    } catch (failure) {
      if (active) await AlertDialog.show({
        title: "无法分享文件",
        description: (failure as { code?: string })?.code === "ENOENT"
          ? "作品文件已移除或移动"
          : failure instanceof Error ? failure.message : String(failure),
        actions: [{ id: "close", label: "关闭" }],
      });
    } finally {
      if (active) busy.set(false);
    }
  }
  return (
    <If when={available()}>
      <View ref={anchor}>
        <Button class="min-h-11 min-w-20 items-center justify-center" disabled={busy()} onPress={share}>
          <Text>{busy() ? "正在分享…" : props.label}</Text>
        </Button>
      </View>
    </If>
  );
}
