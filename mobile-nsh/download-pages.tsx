import { t } from "nsh/i18n";
import { cleanup, signal, Text, View } from "nsh";
import { WorkActivity } from "pixeval/reader";
import type { LinkTarget } from "./pixiv-links";
import { pageNumbers } from "./page-ranges";
import { AppButton, IconButton } from "./ui/button";
import { ErrorBanner, NoticeBar } from "./ui/controls";
import { TextField } from "./ui/input";
import { BottomSheet } from "./ui/sheet";

export function DownloadPages(props: { uid: string; target: LinkTarget; count: number; compact?: boolean }) {
  const open = signal(false), input = signal(""), selected = signal<number[]>([]);
  const busy = signal(false), receipt = signal(""), error = signal("");
  let live = true;
  cleanup(() => { live = false; });
  function edit() {
    selected.set([]); receipt.set(""); error.set("");
  }
  function show() { edit(); open.set(true); }
  function check() {
    edit();
    try { selected.set(pageNumbers(input(), props.count)); }
    catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      error.set(message === "works.PageBounds" ? t("works.PageBounds", { total: props.count }) :
        message === "works.InvalidPages" ? t("works.InvalidPages") : message);
    }
  }
  async function submit() {
    const pages = selected();
    if (busy() || !pages.length) return;
    busy.set(true); receipt.set(""); error.set("");
    try {
      const result = await WorkActivity.downloadPages(props.uid, props.target, pages);
      if (!live) return;
      selected.set([]); input.set(result.failed.join(", "));
      receipt.set(t("works.QueuedPages", { added: result.added, existing: pages.length - result.added - result.failed.length }));
      if (result.failed.length) error.set(t("works.RetryPages", { count: result.failed.length, error: result.error }));
    } catch (e) {
      if (live) error.set(String(e));
    } finally {
      if (live) busy.set(false);
    }
  }
  return <>
    <If when={props.compact} else={
      <AppButton testID="detail-pick-pages" variant="outline" icon="layers" label={t("works.PickPages")} onPress={show} disabled={busy()} />
    }><IconButton testID="detail-pick-pages" icon="layers" accessibilityLabel={t("works.PickPages")} onPress={show} disabled={busy()} /></If>
    <BottomSheet open={open()} onOpenChange={open.set} title={t("works.PickPages")} testID="download-pages-sheet">
      <If when={!selected().length}>
        <TextField testID="download-page-numbers" label={t("works.PageNumbers")} value={input()}
          placeholder={t("works.PageHint", { total: props.count })} onChange={({value}) => { input.set(value); edit(); }} />
        <AppButton icon="check" variant="primary" disabled={!input().trim()} label={t("works.CheckPages")} onPress={check} />
      </If>
      <If when={selected().length}>
        <Text class="text-base font-semibold text-card-foreground">{t("works.SelectedPages", { count: selected().length })}</Text>
        <Text class="text-sm text-muted-foreground">{input()}</Text>
        <View class="flex-row flex-wrap gap-2">
          <AppButton icon="edit" variant="outline" disabled={busy()} label={t("works.EditPages")} onPress={edit} />
          <AppButton icon="download" variant="primary" loading={busy()} label={t("works.ConfirmPages")} onPress={submit} />
        </View>
      </If>
      <If when={receipt()}><NoticeBar message={receipt()} /></If>
      <If when={error()}><ErrorBanner message={error()} /></If>
    </BottomSheet>
  </>;
}
