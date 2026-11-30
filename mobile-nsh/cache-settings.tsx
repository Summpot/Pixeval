import { cleanup, Scroll, signal, Text } from "nsh";
import { AlertDialog, Button, MenuButton, NavPage } from "nsh/base";
import { ReaderImageCache } from "pixeval/reader";
import { t } from "nsh/i18n";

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

  async function clearHistory(kind: "browse" | "search" | "downloads", label: string) {
    const profile = usage()?.profile;
    if (!profile || busy()) return;
    busy.set(true);
    notice.set("");
    try {
      const answer = await AlertDialog.show({
        title: label,
        description: kind === "downloads" ? t("data.DownloadEffect") : t("data.ProfileOnly"),
        closeOnEscape: true,
        actions: [
          { id: "keep", label: t("data.Cancel"), role: "cancel" },
          { id: "clear", label: t("data.Clear"), role: "destructive" },
        ],
      });
      if (!active || answer.action !== "clear") return;
      await ReaderImageCache.clearHistory(profile, kind);
      if (active) notice.set(t("data.Cleared"));
    } catch (error) {
      if (active) notice.set(error instanceof Error ? error.message : String(error));
    } finally {
      if (active) busy.set(false);
    }
  }

  async function update(clear: boolean, limit?: number) {
    if (busy()) return;
    busy.set(true);
    notice.set("");
    try {
      if (clear) {
        const answer = await AlertDialog.show({
          title: t("data.ConfirmCache"),
          description: t("data.CacheEffect"),
          closeOnEscape: true,
          actions: [
            { id: "keep", label: t("data.Cancel"), role: "cancel" },
            { id: "clear", label: t("data.Purge"), role: "destructive" },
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
        if (clear) notice.set(t("data.CacheCleared"));
      }
    } catch (error) {
      if (active) notice.set(error instanceof Error ? error.message : String(error));
    } finally {
      if (active) busy.set(false);
    }
  }
  void update(false);
  return (
    <NavPage title={t("data.Title")}>
      <Scroll class="flex-1" contentClass="gap-3 p-4">
        <If when={usage()}>
          <Text>{t("data.Entries", { count: usage()!.memoryEntries })}</Text>
          <Text>{t("data.Memory", { size: bytes(usage()!.memoryBytes) })}</Text>
          <Text>{t("data.Disk", { size: bytes(usage()!.diskCapacityBytes) })}</Text>
          <MenuButton class="min-h-11" testID="cache-limit" accessibilityLabel={t("data.Limit")} disabled={busy()}
            items={[64,128,256,512,1024,2048,4096].map(mib=>({id:String(mib),label:`${mib} MiB`,checked:mib===usage()!.requestedMib}))}
            onSelect={({id})=>update(false,Number(id))}><Text>{`${t("data.Limit")} · ${usage()!.requestedMib} MiB`}</Text></MenuButton>
          <If when={usage()!.requestedMib * 1048576 !== usage()!.diskCapacityBytes}><Text>{t("data.Restart")}</Text></If>
        </If>
        <If when={busy()}><Text>{t("data.Busy")}</Text></If>
        <If when={notice()}><Text>{notice()}</Text></If>
        <Button class="min-h-11 justify-center" disabled={busy()} onPress={() => update(false)}>
          <Text>{t("data.Refresh")}</Text>
        </Button>
        <Button class="min-h-11 justify-center" disabled={busy() || !usage()} onPress={() => update(true)}>
          <Text>{t("data.ClearCache")}</Text>
        </Button>
        <Button class="min-h-11 justify-center" disabled={busy() || !usage()}
          onPress={() => clearHistory("browse", t("data.Browse"))}><Text>{t("data.Browse")}</Text></Button>
        <Button class="min-h-11 justify-center" disabled={busy() || !usage()}
          onPress={() => clearHistory("search", t("data.Search"))}><Text>{t("data.Search")}</Text></Button>
        <Button class="min-h-11 justify-center" disabled={busy() || !usage()}
          onPress={() => clearHistory("downloads", t("data.Downloads"))}><Text>{t("data.Downloads")}</Text></Button>
      </Scroll>
    </NavPage>
  );
}
