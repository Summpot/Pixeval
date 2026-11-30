import {cleanup,effect,lifecycle,platform,signal,Text,View} from "nsh";
import {AlertDialog,Button} from "nsh/base";
import {ExportFolder} from "pixeval/reader";

const folderRevision = signal(0);
const publicationError = signal("");
const changed = () => folderRevision.set(folderRevision() + 1);

export function watchFolderDownloads(profile: () => string) {
  if (platform.os !== "android") return;
  let stop: (() => void) | undefined;
  let generation = 0;
  effect(() => {
    const active = lifecycle() === "active";
    profile();
    folderRevision();
    const own = ++generation;
    stop?.();
    stop = undefined;
    publicationError.set("");
    if (active) stop = ExportFolder.observeCompleted(error => {
      if (own === generation) publicationError.set(error);
    });
  });
  cleanup(() => { ++generation; stop?.(); });
}

export function FolderSettings(){
  const folder=signal<Awaited<ReturnType<typeof ExportFolder.read>>|null>(null);
  const busy=signal(false),error=signal("");
  let active=true;
  cleanup(()=>{active=false;});
  async function update(action:"read"|"choose"|"forget"|"automatic"){
    if(busy())return;
    busy.set(true);error.set("");
    try{
      const previous=folder();
      if (action === "automatic" && previous && !previous.automatic) {
        const answer = await AlertDialog.show({
          title:"自动保存队列成品？",
          description:`Pixeval 在前台时，会将已有和后续完成的普通下载及订阅下载保存到“${previous.name}”。同名文件按下载设置处理。`,
          closeOnEscape:true,
          actions:[{id:"cancel",label:"取消",role:"cancel"},{id:"enable",label:"启用自动保存"}]
        });
        if (!active || answer.action !== "enable") return;
      }
      const result=!previous||action==="read" ? await ExportFolder.read()
        : action==="automatic" ? await ExportFolder.setAutomatic(previous.profile, !previous.automatic)
        : action==="choose" ? await ExportFolder.choose(previous.profile) : await ExportFolder.forget(previous.profile);
      if(action!=="read")changed();
      if(active)folder.set(result);
    }catch(e){if(active)error.set(String(e));}
    finally{if(active)busy.set(false);}
  }
  void update("read");
  return <View class="gap-1">
    <Text>{folder()?.name ? `导出目录 · ${folder()!.name}${folder()!.writable?"":"（请重新授权）"}` : "尚未选择导出目录"}</Text>
    <Button class="min-h-11" disabled={busy()} onPress={()=>update(folder()?"choose":"read")}>
      <Text>{folder()?"选择授权目录":"读取目录授权"}</Text>
    </Button>
    <If when={folder()?.name}><Button class="min-h-11" disabled={busy()} onPress={()=>update("forget")}>
      <Text>解除此资料的目录授权</Text></Button></If>
    <If when={folder()?.writable || folder()?.automatic}><Button class="min-h-11" disabled={busy()} onPress={()=>update("automatic")}>
      <Text>{folder()?.automatic ? "关闭队列自动保存" : "自动保存队列成品"}</Text>
    </Button></If>
    <If when={folder()?.automatic && publicationError()}><Text>{publicationError()}</Text>
      <Button class="min-h-11" disabled={busy()} onPress={changed}><Text>重试自动保存</Text></Button>
    </If>
    <If when={error()}><Text>{error()}</Text></If>
  </View>;
}
