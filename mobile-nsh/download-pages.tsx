import { t } from "nsh/i18n";
import { cleanup, signal, Text, View } from "nsh";
import { Button, Input } from "nsh/base";
import { WorkActivity } from "pixeval/reader";
import type { LinkTarget } from "./pixiv-links";
import { pageNumbers } from "./page-ranges";

export function DownloadPages(props: {uid: string; target: LinkTarget; count: number}) {
  const open=signal(false), input=signal(""), selected=signal<number[]>([]), busy=signal(false), status=signal("");
  let active=true; cleanup(() => { active=false; });
  function check() {
    try { selected.set(pageNumbers(input(),props.count)); status.set(""); }
    catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      status.set(message === "works.PageBounds" ? t("works.PageBounds", { total: props.count }) :
        message === "works.InvalidPages" ? t("works.InvalidPages") : message);
    }
  }
  async function submit() {
    const pages=selected();
    if (busy() || !pages.length) return;
    busy.set(true); status.set("");
    try {
      const result=await WorkActivity.downloadPages(props.uid,props.target,pages);
      if (!active) return;
      input.set(result.failed.join(", ")); selected.set([]);
      status.set(t("works.QueuedPages", { added: result.added, existing: pages.length - result.added - result.failed.length }) +
        (result.failed.length ? " · " + t("works.RetryPages", { count: result.failed.length, error: result.error }) : ""));
    } catch(e) { if (active) status.set(String(e)); }
    finally { if(active) busy.set(false); }
  }
  return <View class="gap-1">
    <Button class="min-h-11 justify-center" disabled={busy()} onPress={() => { open.set(!open()); selected.set([]); }}>
      <Text>{open() ? t("works.HidePages") : t("works.PickPages")}</Text></Button>
    <If when={open()}>
      <If when={!selected().length}><Input value={input()} accessibilityLabel={t("works.PageNumbers")} placeholder={t("works.PageHint", { total: props.count })}
        onChange={({value}) => { input.set(value); status.set(""); }} />
        <Button class="min-h-11" disabled={!input().trim()} onPress={check}><Text>{t("works.CheckPages")}</Text></Button></If>
      <If when={selected().length}><Text>{t("works.SelectedPages", { count: selected().length })}</Text>
        <View class="flex-row gap-2"><Button class="min-h-11 flex-1" disabled={busy()} onPress={() => selected.set([])}><Text>{t("works.EditPages")}</Text></Button>
          <Button class="min-h-11 flex-1" disabled={busy()} onPress={submit}><Text>{t("works.ConfirmPages")}</Text></Button></View></If>
      <If when={status()}><Text>{status()}</Text></If>
    </If>
  </View>;
}
