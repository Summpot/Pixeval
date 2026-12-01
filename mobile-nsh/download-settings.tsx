import { t } from "nsh/i18n";
import { cleanup, platform, Scroll, signal, Text, View } from "nsh";
import { FolderSettings } from "./export-folder";
import { NavPage } from "nsh/base";
import { AppButton } from "./ui/button";
import { ErrorBanner, NoticeBar, SettingSwitchRow } from "./ui/controls";
import { TextField } from "./ui/input";
import { ReaderSlider } from "./ui/reader-slider";
import { SettingGroup, SettingMenu } from "./ui/settings-group";
import { DownloadSettings } from "pixeval/reader";

type Options = Awaited<ReturnType<typeof DownloadSettings.read>>;
const formats = () => ({
  manga: {name:t("files.Manga"), items:[["Original",t("files.Pages")],["Zip","ZIP"],["Cbz","CBZ"]]},
  animation: {name:t("files.Animation"), items:[["Original",t("files.Frames")],["OriginalZip",t("files.FrameZip")],["Gif","GIF"],["Apng","APNG"],["Webp","WebP"],["Mp4","MP4"]]},
  novel: {name:t("files.Novel"), items:[["OriginalTxt","TXT"],["Md","Markdown"],["Html","HTML"],["Epub","EPUB"]]},
});
const kinds: (keyof ReturnType<typeof formats>)[]=["manga","animation","novel"];

function previewRow(row: string) {
  // The native preview returns a category followed by the actual relative paths.
  const split = row.indexOf(" · ");
  const kind = row.slice(0, split);
  const text = kind === "插画" ? "settingsUi.IllustrationPath" : kind === "漫画" ? "settingsUi.MangaPath"
    : kind === "小说" ? "settingsUi.NovelPath" : null;
  return text ? t(text, { path: row.slice(split + 3) }) : row;
}

export function QueueSettings() {
  const value=signal<Options | null>(null), busy=signal(false), message=signal(""), examples=signal<string[]>([]);
  const failed=signal(false);
  let active=true;
  cleanup(() => { active=false; });
  async function load() {
    busy.set(true);
    try { const prefs=await DownloadSettings.read(); if (active) { value.set(prefs); message.set(""); } }
    catch(e) { if (active) { failed.set(true); message.set(String(e)); } }
    finally { if (active) busy.set(false); }
  }
  function change(update: Partial<Options>) {
    if (busy() || !value()) return;
    value.set({...value()!,...update}); examples.set([]); message.set("");
  }
  async function apply(save: boolean) {
    if (busy() || !value()) return;
    busy.set(true); message.set(""); failed.set(false); examples.set([]);
    try {
      const selected=value()!, result=await DownloadSettings.preview(selected);
      if (save) await DownloadSettings.save(selected);
      if (active) { examples.set(result); if (save) message.set(t("files.Saved")); }
    } catch(e) { if (active) { failed.set(true); message.set(e instanceof Error ? e.message : String(e)); } }
    finally { if (active) busy.set(false); }
  }
  const label=(kind:keyof ReturnType<typeof formats>) => formats()[kind].items.find(([id]) => id===value()?.[kind])?.[1] ?? value()?.[kind];
  void load();
  return <NavPage title={t("shell.DownloadSettings")}><Scroll class="flex-1 bg-background" contentClass="gap-4 p-4" keyboardShouldPersistTaps="handled">
    <If when={value()}>
      <SettingGroup title={t("settingsUi.Formats")}>
        <Each of={kinds}>{key => <SettingMenu testID={"download-format-" + key()} label={`${formats()[key()].name} · ${label(key())}`} disabled={busy()}
          items={formats()[key()].items.filter(([id]) => id!=="Mp4" || value()!.mp4Available).map(([id,label]) => ({id,label,checked:id===value()![key()]}))}
          onSelect={({id}) => change({[key()]:id})}/>}</Each>
      </SettingGroup>
      <SettingGroup title={t("settingsUi.Naming")}>
        <TextField testID="download-pattern" label={t("files.Pattern")} value={value()!.pattern} style={{ fontFamily: "monospace" }}
          disabled={busy()} autoCorrect={false} autoCapitalize="none" onChange={({value}) => change({pattern:value})} />
        <AppButton testID="download-preview" variant="tonal" icon="eye" label={t("files.Preview")} disabled={busy()} onPress={() => apply(false)}/>
        <If when={examples().length > 0}><View class="gap-2 rounded-xl bg-muted p-3" testID="download-examples">
          <Text role="header" class="font-semibold text-foreground">{t("settingsUi.Examples")}</Text>
          <Each of={examples()}>{row => <Text style={{fontFamily:"monospace", userSelect:"text"}} class="text-sm text-foreground">{previewRow(row())}</Text>}</Each>
        </View></If>
      </SettingGroup>
      <SettingGroup title={t("settingsUi.Queue")}>
        <Text class="text-card-foreground">{t("files.Concurrent", {count: value()!.concurrency})}</Text>
        <ReaderSlider testID="download-concurrency" min={1} max={64} step={1} value={value()!.concurrency} disabled={busy()}
          accessibilityLabel={t("files.Number")} onChange={({value}) => change({concurrency:Number(value)})}/>
        <SettingSwitchRow testID="download-overwrite" label={t("files.Replace")} checked={value()!.overwrite} disabled={busy()}
          onChange={overwrite => change({overwrite})} />
        <AppButton testID="download-save" variant="primary" icon="check" label={t("files.Save")} disabled={busy()} onPress={() => apply(true)}/>
      </SettingGroup>
      <If when={message() && !failed()}><NoticeBar testID="download-settings-notice" message={message()}/></If>
      <If when={message() && failed()}><ErrorBanner testID="download-settings-notice" message={message()}/></If>
      <If when={platform.os==="android" || platform.os==="ios"}><FolderSettings/></If>
    </If>
    <If when={!value() && !busy()}><ErrorBanner testID="download-settings-notice" message={message()}
      action={<AppButton label={t("files.Reload")} onPress={load}/>}/></If>
  </Scroll></NavPage>;
}
