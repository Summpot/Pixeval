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
    catch (e) { status.set(e instanceof Error ? e.message : String(e)); }
  }
  async function submit() {
    const pages=selected();
    if (busy() || !pages.length) return;
    busy.set(true); status.set("");
    try {
      const result=await WorkActivity.downloadPages(props.uid,props.target,pages);
      if (!active) return;
      input.set(result.failed.join(", ")); selected.set([]);
      status.set(`新建 ${result.added} 页，已在队列 ${pages.length-result.added-result.failed.length} 页` +
        (result.failed.length ? `，待重试 ${result.failed.length} 页 · ${result.error}` : ""));
    } catch(e) { if (active) status.set(String(e)); }
    finally { if(active) busy.set(false); }
  }
  return <View class="gap-1">
    <Button class="min-h-11 justify-center" disabled={busy()} onPress={() => { open.set(!open()); selected.set([]); }}>
      <Text>{open() ? "收起选页下载" : "选页下载"}</Text></Button>
    <If when={open()}>
      <If when={!selected().length}><Input value={input()} accessibilityLabel="下载页码" placeholder={`1–${props.count} 页，例如 1, 3-5`}
        onChange={({value}) => { input.set(value); status.set(""); }} />
        <Button class="min-h-11" disabled={!input().trim()} onPress={check}><Text>检查页码</Text></Button></If>
      <If when={selected().length}><Text>{`将下载所选 ${selected().length} 页`}</Text>
        <View class="flex-row gap-2"><Button class="min-h-11 flex-1" disabled={busy()} onPress={() => selected.set([])}><Text>修改页码</Text></Button>
          <Button class="min-h-11 flex-1" disabled={busy()} onPress={submit}><Text>确认下载所选页</Text></Button></View></If>
      <If when={status()}><Text>{status()}</Text></If>
    </If>
  </View>;
}
