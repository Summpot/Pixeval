import { cleanup, platform, Scroll, signal, Text, View } from "nsh";
import { FolderSettings } from "./export-folder";
import { Button, Input, MenuButton, NavPage, Slider } from "nsh/base";
import { DownloadSettings } from "pixeval/reader";

type Options = Awaited<ReturnType<typeof DownloadSettings.read>>;
const formats = {
  manga: {name:"漫画格式", items:[["Original","逐页原图"],["Zip","ZIP"],["Cbz","CBZ"]]},
  animation: {name:"Ugoira 格式", items:[["Original","原始帧与时序"],["OriginalZip","Pixiv ZIP 与时序 JSON"],["Gif","GIF"],["Apng","APNG"],["Webp","WebP"],["Mp4","MP4"]]},
  novel: {name:"小说格式", items:[["OriginalTxt","TXT"],["Md","Markdown"],["Html","HTML"],["Epub","EPUB"]]},
};
const kinds: (keyof typeof formats)[]=["manga","animation","novel"];

export function QueueSettings() {
  const value=signal<Options | null>(null), busy=signal(false), message=signal(""), examples=signal<string[]>([]);
  let active=true;
  cleanup(() => { active=false; });
  async function load() {
    busy.set(true);
    try { const prefs=await DownloadSettings.read(); if (active) { value.set(prefs); message.set(""); } }
    catch(e) { if (active) message.set(String(e)); }
    finally { if (active) busy.set(false); }
  }
  function change(update: Partial<Options>) {
    if (busy() || !value()) return;
    value.set({...value()!,...update}); examples.set([]); message.set("");
  }
  async function apply(save: boolean) {
    if (busy() || !value()) return;
    busy.set(true); message.set(""); examples.set([]);
    try {
      const selected=value()!, result=await DownloadSettings.preview(selected);
      if (save) await DownloadSettings.save(selected);
      if (active) { examples.set(result); if (save) message.set("已保存下载设置"); }
    } catch(e) { if (active) message.set(e instanceof Error ? e.message : String(e)); }
    finally { if (active) busy.set(false); }
  }
  const label=(kind:keyof typeof formats) => formats[kind].items.find(([id]) => id===value()?.[kind])?.[1] ?? value()?.[kind];
  void load();
  return <NavPage title="下载设置"><Scroll class="flex-1" contentClass="gap-2 p-4" keyboardShouldPersistTaps="handled">
    <If when={value()}><Text>下载路径宏</Text><Input testID="download-pattern" value={value()!.pattern} accessibilityLabel="下载路径宏"
      autoCorrect={false} autoCapitalize="none" onChange={({value}) => change({pattern:value})} />
      <Text>{`同时下载 · ${value()!.concurrency}`}</Text>
      <Slider class="min-h-11" min={1} max={64} step={1} value={value()!.concurrency} disabled={busy()} accessibilityLabel="同时下载数量"
        onChange={({value}) => change({concurrency:Number(value)})} />
      <MenuButton class="min-h-11 justify-center" disabled={busy()} accessibilityLabel={`同名文件 · ${value()!.overwrite ? "覆盖" : "保留"}`}
        items={[{id:"keep",label:"保留已有文件",checked:!value()!.overwrite},{id:"replace",label:"覆盖已有文件",checked:value()!.overwrite}]}
        onSelect={({id}) => change({overwrite:id === "replace"})}><Text>{value()!.overwrite ? "覆盖已有文件" : "保留已有文件"}</Text></MenuButton>
      <Each of={kinds}>{key => <MenuButton class="min-h-11 justify-center" disabled={busy()} accessibilityLabel={`${formats[key()].name} · ${label(key())}`}
        items={formats[key()].items.filter(([id]) => id!=="Mp4" || value()!.mp4Available).map(([id,label]) => ({id,label,checked:id===value()![key()]}))}
        onSelect={({id}) => change({[key()]:id})}><Text>{`${formats[key()].name} · ${label(key())}`}</Text></MenuButton>}</Each>
      <View class="flex-row gap-2"><Button class="min-h-11 flex-1" disabled={busy()} onPress={() => apply(false)}><Text>预览四类路径</Text></Button>
        <Button class="min-h-11 flex-1" disabled={busy()} onPress={() => apply(true)}><Text>保存下载设置</Text></Button></View>
      <Each of={examples()}>{row => <Text>{row()}</Text>}</Each>
      <If when={platform.os==="android"}><FolderSettings/></If>
    </If>
    <If when={message()}><Text testID="download-settings-notice">{message()}</Text></If>
    <If when={!value() && !busy()}><Button class="min-h-11" onPress={load}><Text>重新读取设置</Text></Button></If>
  </Scroll></NavPage>;
}
