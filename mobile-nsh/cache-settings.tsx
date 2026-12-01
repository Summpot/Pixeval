import { cleanup, Scroll, signal, Text } from "nsh";
import { AlertDialog, NavPage } from "nsh/base";
import { AppButton } from "./ui/button";
import { NoticeBar } from "./ui/controls";
import { SettingGroup, SettingMenu } from "./ui/settings-group";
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
      <Scroll class="flex-1 bg-background" contentClass="gap-4 p-4">
        <SettingGroup title={t("settingsUi.Cache")} testID="settings-cache">
        <If when={usage()}>
          <Text class="text-card-foreground">{t("data.Entries", { count: usage()!.memoryEntries })}</Text>
          <Text class="text-card-foreground">{t("data.Memory", { size: bytes(usage()!.memoryBytes) })}</Text>
          <Text class="text-card-foreground">{t("data.Disk", { size: bytes(usage()!.diskCapacityBytes) })}</Text>
          <SettingMenu label={`${t("data.Limit")} · ${usage()!.requestedMib} MiB`} testID="cache-limit" accessibilityLabel={t("data.Limit")} disabled={busy()}
            items={[64,128,256,512,1024,2048,4096].map(mib=>({id:String(mib),label:`${mib} MiB`,checked:mib===usage()!.requestedMib}))}
            onSelect={({id})=>update(false,Number(id))}/>
          <If when={usage()!.requestedMib * 1048576 !== usage()!.diskCapacityBytes}><NoticeBar message={t("data.Restart")}/></If>
        </If>
        <AppButton icon="refresh" label={t("data.Refresh")} disabled={busy()} onPress={() => update(false)}/>
        <AppButton icon="trash" variant="outline" label={t("data.ClearCache")} disabled={busy() || !usage()} onPress={() => update(true)}/>
        </SettingGroup>
        <SettingGroup title={t("settingsUi.History")} testID="settings-history">
          <Each of={["browse","search","downloads"] as const}>{kind => {
            const label = () => t(kind() === "browse" ? "data.Browse" : kind() === "search" ? "data.Search" : "data.Downloads");
            return <AppButton variant="outline" label={label()} disabled={busy() || !usage()} onPress={() => clearHistory(kind(), label())}/>;
          }}</Each>
        </SettingGroup>
        <If when={busy()}><NoticeBar message={t("data.Busy")}/></If>
        <If when={notice()}><NoticeBar message={notice()}/></If>
      </Scroll>
    </NavPage>
  );
}
