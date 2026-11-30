import { cleanup, Scroll, signal, Text } from "nsh";
import { AlertDialog, Button, MenuButton, NavPage } from "nsh/base";
import { ReaderImageCache } from "pixeval/reader";

function bytes(value: number) {
  if (value < 1024) return `${value} B`;
  if (value < 1024 ** 2) return `${(value / 1024).toFixed(1)} KiB`;
  return `${(value / 1024 ** 2).toFixed(1)} MiB`;
}

export function CacheSettings() {
  const usage = signal<Awaited<ReturnType<typeof ReaderImageCache.usage>> | null>(null);
  const busy = signal(false);
  const notice = signal("");
  let active = true;
  cleanup(() => { active = false; });

  async function update(clear: boolean, limit?: number) {
    if (busy()) return;
    busy.set(true);
    notice.set("");
    try {
      if (clear) {
        const answer = await AlertDialog.show({
          title: "清理图片缓存？",
          description: "下次阅读时将重新加载图片。已下载的文件和阅读进度会保留。",
          closeOnEscape: true,
          actions: [
            { id: "keep", label: "取消", role: "cancel" },
            { id: "clear", label: "清理", role: "destructive" },
          ],
        });
        if (!active || answer.action !== "clear") return;
      }
      const profile = usage()?.profile;
      const next = clear && profile ? await ReaderImageCache.clear(profile)
        : limit !== undefined && profile ? await ReaderImageCache.setLimit(profile, limit)
        : await ReaderImageCache.usage();
      if (active) {
        usage.set(next);
        if (clear) notice.set("已清理图片缓存");
      }
    } catch (error) {
      if (active) notice.set(error instanceof Error ? error.message : String(error));
    } finally {
      if (active) busy.set(false);
    }
  }
  void update(false);
  return (
    <NavPage title="图片缓存">
      <Scroll class="flex-1" contentClass="gap-3 p-4">
        <If when={usage()}>
          <Text>{`内存缓存 · ${usage()!.memoryEntries} 项`}</Text>
          <Text>{`内存占用 · ${bytes(usage()!.memoryBytes)}`}</Text>
          <Text>{`磁盘缓存容量 · ${bytes(usage()!.diskCapacityBytes)}`}</Text>
          <MenuButton class="min-h-11" testID="cache-limit" accessibilityLabel="设置缓存上限" disabled={busy()}
            items={[64,128,256,512,1024,2048,4096].map(mib=>({id:String(mib),label:`${mib} MiB`,checked:mib===usage()!.requestedMib}))}
            onSelect={({id})=>update(false,Number(id))}><Text>{`设置缓存上限 · ${usage()!.requestedMib} MiB`}</Text></MenuButton>
          <If when={usage()!.requestedMib * 1048576 !== usage()!.diskCapacityBytes}><Text>新上限将在下次打开此资料时生效</Text></If>
        </If>
        <If when={busy()}><Text>正在处理…</Text></If>
        <If when={notice()}><Text>{notice()}</Text></If>
        <Button class="min-h-11 justify-center" disabled={busy()} onPress={() => update(false)}>
          <Text>刷新统计</Text>
        </Button>
        <Button class="min-h-11 justify-center" disabled={busy() || !usage()} onPress={() => update(true)}>
          <Text>清理图片缓存</Text>
        </Button>
      </Scroll>
    </NavPage>
  );
}
