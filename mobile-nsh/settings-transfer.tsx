import {cleanup, Scroll, signal, Text} from "nsh";
import {Button, NavPage} from "nsh/base";
import {Diagnostics,SettingsTransfer} from "pixeval/reader";
import {refreshLanguage} from "./ui-language";
import {ShareFile} from "./share-file";

type Preview = Awaited<ReturnType<typeof SettingsTransfer.defaults>>;
const names: Record<string,string> = {
  CultureName:"界面语言", ApiRequestCooldown:"API 请求间隔", TargetFilter:"目标平台", MirrorHost:"图片镜像主机",
  PinnedTags:"置顶标签", BlockedTags:"屏蔽标签", IllustrationRankOption:"插画榜单", NovelRankOption:"小说榜单",
  DefaultSimpleWorkType:"默认搜索类别", DownloadPathMacro:"下载路径宏", OverwriteDownloadedFile:"覆盖同名文件",
  MaxDownloadTaskConcurrencyLevel:"下载并发数", IllustrationDownloadFormat:"插画格式", UgoiraDownloadFormat:"动图格式",
  NovelDownloadFormat:"小说格式", EnableSubscriptionDaemon:"前台订阅同步", SubscriptionDaemonIntervalMinutes:"订阅同步间隔（分钟）",
  SearchDefaultType:"移动端搜索类别", SubscriptionIntervalSeconds:"移动端同步间隔（秒）",
  WorkFilterExpression:"作品筛选条件", DarkTheme:"深色外观", FileCacheSizeLimitInMegabytes:"图片缓存上限（MiB）",
};

function describe(patch: Record<string, unknown>, path: string) {
  const keys=path.split(".");
  let value:unknown=patch;
  for(const key of keys) value=(value as Record<string,unknown>)[key];
  const label=names[keys[keys.length-1]] ?? path;
  const display=Array.isArray(value)?value.join("、"):typeof value==="boolean"?(value?"开":"关"):String(value);
  return label+" · "+(display||"（空）");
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
  return <NavPage title="设置迁移"><Scroll class="flex-1" contentClass="gap-2 p-4">
    <Button class="min-h-11" disabled={busy()} onPress={()=>run(()=>prepare(false))}><Text>导入 settings.yaml</Text></Button>
    <ShareFile title="settings.yaml" label="导出当前设置" file={()=>SettingsTransfer.exportFile()}/>
    <Button class="min-h-11" disabled={busy()} onPress={()=>run(()=>prepare(true))}><Text>预览默认设置</Text></Button>
    <If when={preview()}>
      <Text>将应用到当前资料</Text>
      <Each of={preview()!.applied}>{path=><Text>{describe(JSON.parse(preview()!.patch),path())}</Text>}</Each>
      <Each of={preview()!.skipped}>{path=><Text>已跳过 · {path()}</Text>}</Each>
      <Button class="min-h-11" disabled={busy()} onPress={()=>run(async()=>{
        await SettingsTransfer.apply(preview()!);
        await refreshLanguage();
        Diagnostics.event("settings-applied");
        if(active){preview.set(null);message.set("设置已保存");}
      })}><Text>应用这些设置</Text></Button>
      <Button class="min-h-11" disabled={busy()} onPress={()=>{preview.set(null);message.set("已取消");}}><Text>取消更改</Text></Button>
    </If>
    <If when={message()}><Text testID={failed()?"transfer-error":"transfer-notice"}>{message()}</Text></If>
  </Scroll></NavPage>;
}
