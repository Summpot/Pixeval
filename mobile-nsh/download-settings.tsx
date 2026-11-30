import { t } from "nsh/i18n";
import { cleanup, platform, Scroll, signal, Text, View } from "nsh";
import { FolderSettings } from "./export-folder";
import { Button, Input, MenuButton, NavPage, Slider } from "nsh/base";
import { DownloadSettings } from "pixeval/reader";

type Options = Awaited<ReturnType<typeof DownloadSettings.read>>;
const formats = () => ({
  manga: {name:t("files.Manga"), items:[["Original",t("files.Pages")],["Zip","ZIP"],["Cbz","CBZ"]]},
  animation: {name:t("files.Animation"), items:[["Original",t("files.Frames")],["OriginalZip",t("files.FrameZip")],["Gif","GIF"],["Apng","APNG"],["Webp","WebP"],["Mp4","MP4"]]},
  novel: {name:t("files.Novel"), items:[["OriginalTxt","TXT"],["Md","Markdown"],["Html","HTML"],["Epub","EPUB"]]},
});
const kinds: (keyof ReturnType<typeof formats>)[]=["manga","animation","novel"];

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
      if (active) { examples.set(result); if (save) message.set(t("files.Saved")); }
    } catch(e) { if (active) message.set(e instanceof Error ? e.message : String(e)); }
    finally { if (active) busy.set(false); }
  }
  const label=(kind:keyof ReturnType<typeof formats>) => formats()[kind].items.find(([id]) => id===value()?.[kind])?.[1] ?? value()?.[kind];
  void load();
  return <NavPage title={t("shell.DownloadSettings")}><Scroll class="flex-1" contentClass="gap-2 p-4" keyboardShouldPersistTaps="handled">
    <If when={value()}><Text>{t("files.Pattern")}</Text><Input testID="download-pattern" value={value()!.pattern} accessibilityLabel={t("files.Pattern")}
      autoCorrect={false} autoCapitalize="none" onChange={({value}) => change({pattern:value})} />
      <Text>{t("files.Concurrent", {count: value()!.concurrency})}</Text>
      <Slider class="min-h-11" min={1} max={64} step={1} value={value()!.concurrency} disabled={busy()} accessibilityLabel={t("files.Number")}
        onChange={({value}) => change({concurrency:Number(value)})} />
      <MenuButton class="min-h-11 justify-center" disabled={busy()} accessibilityLabel={value()!.overwrite ? t("files.ReplaceName") : t("files.KeepName")}
        items={[{id:"keep",label:t("files.Keep"),checked:!value()!.overwrite},{id:"replace",label:t("files.Replace"),checked:value()!.overwrite}]}
        onSelect={({id}) => change({overwrite:id === "replace"})}><Text>{value()!.overwrite ? t("files.Replace") : t("files.Keep")}</Text></MenuButton>
      <Each of={kinds}>{key => <MenuButton class="min-h-11 justify-center" disabled={busy()} accessibilityLabel={`${formats()[key()].name} · ${label(key())}`}
        items={formats()[key()].items.filter(([id]) => id!=="Mp4" || value()!.mp4Available).map(([id,label]) => ({id,label,checked:id===value()![key()]}))}
        onSelect={({id}) => change({[key()]:id})}><Text>{`${formats()[key()].name} · ${label(key())}`}</Text></MenuButton>}</Each>
      <View class="flex-row gap-2"><Button class="min-h-11 flex-1" disabled={busy()} onPress={() => apply(false)}><Text>{t("files.Preview")}</Text></Button>
        <Button class="min-h-11 flex-1" disabled={busy()} onPress={() => apply(true)}><Text>{t("files.Save")}</Text></Button></View>
      <Each of={examples()}>{row => <Text>{row()}</Text>}</Each>
      <If when={platform.os==="android" || platform.os==="ios"}><FolderSettings/></If>
    </If>
    <If when={message()}><Text testID="download-settings-notice">{message()}</Text></If>
    <If when={!value() && !busy()}><Button class="min-h-11" onPress={load}><Text>{t("files.Reload")}</Text></Button></If>
  </Scroll></NavPage>;
}
