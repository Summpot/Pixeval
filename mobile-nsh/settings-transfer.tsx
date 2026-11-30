import { t } from "nsh/i18n";
import {cleanup, Scroll, signal, Text} from "nsh";
import {Button, NavPage} from "nsh/base";
import {Diagnostics,SettingsTransfer} from "pixeval/reader";
import {refreshLanguage} from "./ui-language";
import {ShareFile} from "./share-file";

type Preview = Awaited<ReturnType<typeof SettingsTransfer.defaults>>;
const names = {
  CultureName: "transfer.CultureName",
  ApiRequestCooldown: "transfer.ApiRequestCooldown",
  TargetFilter: "transfer.TargetFilter",
  MirrorHost: "transfer.MirrorHost",
  PinnedTags: "transfer.PinnedTags",
  BlockedTags: "transfer.BlockedTags",
  IllustrationRankOption: "transfer.IllustrationRankOption",
  NovelRankOption: "transfer.NovelRankOption",
  DefaultSimpleWorkType: "transfer.DefaultSimpleWorkType",
  DownloadPathMacro: "files.Pattern",
  OverwriteDownloadedFile: "transfer.OverwriteDownloadedFile",
  MaxDownloadTaskConcurrencyLevel: "transfer.MaxDownloadTaskConcurrencyLevel",
  IllustrationDownloadFormat: "transfer.IllustrationDownloadFormat",
  UgoiraDownloadFormat: "transfer.UgoiraDownloadFormat",
  NovelDownloadFormat: "files.Novel",
  EnableSubscriptionDaemon: "transfer.EnableSubscriptionDaemon",
  SubscriptionDaemonIntervalMinutes: "transfer.SubscriptionDaemonIntervalMinutes",
  SearchDefaultType: "transfer.SearchDefaultType",
  SubscriptionIntervalSeconds: "transfer.SubscriptionIntervalSeconds",
  WorkFilterExpression: "transfer.WorkFilterExpression",
  DarkTheme: "transfer.DarkTheme",
  FileCacheSizeLimitInMegabytes: "transfer.FileCacheSizeLimitInMegabytes",
} as const;

function describe(patch: Record<string, unknown>, path: string) {
  const keys=path.split(".");
  let value:unknown=patch;
  for(const key of keys) value=(value as Record<string,unknown>)[key];
  const field=keys[keys.length-1];
  const label=Object.prototype.hasOwnProperty.call(names,field) ? t(names[field as keyof typeof names]) : path;
  const display=Array.isArray(value)?value.join(t("transfer.Join")):typeof value==="boolean"?(value?t("transfer.On"):t("transfer.Off")):String(value);
  return label+" · "+(display||t("transfer.Empty"));
}

export function SettingsTransferPage(){
  const preview=signal<Preview|null>(null), busy=signal(false), message=signal(""), failed=signal(false);
  let active=true;
  cleanup(()=>{active=false;});
  async function run(action:()=>Promise<void>){
    if(busy())return;
    busy.set(true);message.set("");failed.set(false);
    try{await action();}catch(e){if(active){failed.set(true);message.set(String(e));}}
    finally{if(active)busy.set(false);}
  }
  async function prepare(reset:boolean){
    preview.set(null);
    const next=await (reset?SettingsTransfer.defaults():SettingsTransfer.pick());
    if(active)preview.set(next);
  }
  return <NavPage title={t("shell.Transfer")}><Scroll class="flex-1" contentClass="gap-2 p-4">
    <Button class="min-h-11" disabled={busy()} onPress={()=>run(()=>prepare(false))}><Text>{t("transfer.Import")}</Text></Button>
    <ShareFile title="settings.yaml" label={t("transfer.Export")} file={()=>SettingsTransfer.exportFile()}/>
    <Button class="min-h-11" disabled={busy()} onPress={()=>run(()=>prepare(true))}><Text>{t("transfer.Defaults")}</Text></Button>
    <If when={preview()}>
      <Text>{t("transfer.Preview")}</Text>
      <Each of={preview()!.applied}>{path=><Text>{describe(JSON.parse(preview()!.patch),path())}</Text>}</Each>
      <Each of={preview()!.skipped}>{path=><Text>{t("transfer.Skipped", {path:path()})}</Text>}</Each>
      <Button class="min-h-11" disabled={busy()} onPress={()=>run(async()=>{
        await SettingsTransfer.apply(preview()!);
        await refreshLanguage();
        Diagnostics.event("settings-applied");
        if(active){preview.set(null);message.set("saved");}
      })}><Text>{t("transfer.Apply")}</Text></Button>
      <Button class="min-h-11" disabled={busy()} onPress={()=>{preview.set(null);message.set("cancelled");}}><Text>{t("transfer.Cancel")}</Text></Button>
    </If>
    <If when={message()}><Text testID={failed()?"transfer-error":"transfer-notice"}>{failed() ? message() : message() === "saved" ? t("transfer.Saved") : t("transfer.Cancelled")}</Text></If>
  </Scroll></NavPage>;
}
