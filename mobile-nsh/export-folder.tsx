import { t } from "nsh/i18n";
import {cleanup,effect,lifecycle,platform,signal,Text,View} from "nsh";
import {AlertDialog,Button} from "nsh/base";
import {ExportFolder} from "pixeval/reader";

const folderRevision = signal(0);
const publicationError = signal("");
const changed = () => folderRevision.set(folderRevision() + 1);

export function watchFolderDownloads(profile: () => string) {
  if (platform.os !== "android" && platform.os !== "ios") return;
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
          title:t("files.AutoPrompt"),
          description:t("files.AutoDescription",{folder:previous.name}),
          closeOnEscape:true,
          actions:[{id:"cancel",label:t("files.Cancel"),role:"cancel"},{id:"enable",label:t("files.Enable")}]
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
    <Text>{folder()?.name ? t(folder()!.writable ? "files.Folder" : "files.GrantAgain", {folder:folder()!.name}) : t("files.NoFolder")}</Text>
    <Button class="min-h-11" disabled={busy()} onPress={()=>update(folder()?"choose":"read")}>
      <Text>{folder()?t("files.Choose"):t("files.Read")}</Text>
    </Button>
    <If when={folder()?.name}><Button class="min-h-11" disabled={busy()} onPress={()=>update("forget")}>
      <Text>{t("files.Forget")}</Text></Button></If>
    <If when={folder()?.writable || folder()?.automatic}><Button class="min-h-11" disabled={busy()} onPress={()=>update("automatic")}>
      <Text>{folder()?.automatic ? t("files.Disable") : t("files.AutoSave")}</Text>
    </Button></If>
    <If when={folder()?.automatic && publicationError()}><Text>{publicationError()}</Text>
      <Button class="min-h-11" disabled={busy()} onPress={changed}><Text>{t("files.RetryAuto")}</Text></Button>
    </If>
    <If when={error()}><Text>{error()}</Text></If>
  </View>;
}
