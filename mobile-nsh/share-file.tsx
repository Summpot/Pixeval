import { t } from "nsh/i18n";
import { cleanup, platform, signal, Text, View, type ViewRef } from "nsh";
import { AlertDialog, Button } from "nsh/base";
import { Share } from "nsh-extra";
import { Diagnostics, DocumentExport, ExportFolder } from "pixeval/reader";

export function ShareFile(props: { title: string; file: () => string | Promise<string>; label: string; image?:boolean; saveToFolder?: (profile: string) => Promise<{name: string; written: boolean}> }) {
  const available = signal(false);
  const busy = signal(false);
  const notice = signal("");
  let anchor: ViewRef | undefined;
  let active = true;
  cleanup(() => { active = false; });
  void Share.available().then((value) => { if (active) available.set(value); });

  async function share(action:"share"|"save"|"copy"|"album"|"folder"="share") {
    if (busy()) return;
    busy.set(true);
    notice.set("");
    try {
      const title = props.title;
      let folder;
      if(action==="folder") {
        folder=await ExportFolder.read();
        if(!folder.writable && active)folder=await ExportFolder.choose(folder.profile);
        if(!folder.writable || !active)return;
      }
      if (action === "folder" && folder && props.saveToFolder) {
        const result = await props.saveToFolder(folder.profile);
        if (active) notice.set(result.written ? t("files.SavedFile",{folder:folder.name,name:result.name}) : t("files.KeptFile",{name:result.name}));
        return;
      }
      const file = await props.file();
      if (!active) return;
      if(action==="folder" && folder){
        const name=await ExportFolder.append(folder.profile,file);
        if(active)notice.set(t("files.SavedFile",{folder:folder.name,name}));
      } else if(action==="album"){
        await DocumentExport.album(file);
        if(active)notice.set(t(platform.os === "ios" ? "files.PhotosSaved" : "files.AlbumSaved"));
      } else if(action==="copy"){
        await DocumentExport.copyImage(file);
        if(active)notice.set(t("files.CopyRequested"));
      } else if (action==="save") {
        const written = await DocumentExport.save(file);
        Diagnostics.event(written?"file-saved":"file-save-cancelled");
        if (active && written) notice.set(t("files.LocationSaved"));
      } else await Share.show({ title, files: [file], anchor });
    } catch (failure) {
      Diagnostics.event("file-action-failed");
      if (active) await AlertDialog.show({
        title: action==="copy" ? t("files.CopyError") : action==="album" ? t("files.AlbumError") : action==="folder"||action==="save" ? t("files.SaveError") : t("files.ShareError"),
        description: (failure as { code?: string })?.code === "ENOENT"
          ? t("files.Moved")
          : failure instanceof Error ? failure.message : String(failure),
        actions: [{ id: "close", label: t("files.Close") }],
      });
    } finally {
      if (active) busy.set(false);
    }
  }
  return (
    <View class="gap-1">
      <View class="flex-row flex-wrap gap-1" ref={anchor}>
        <If when={available()}><Button class="min-h-11 min-w-20 items-center justify-center" disabled={busy()} onPress={()=>share()}>
          <Text>{busy() ? t("files.Sharing") : props.label}</Text>
        </Button></If>
        <If when={platform.os==="android" || platform.os==="ios"}><Button class="min-h-11" disabled={busy()} onPress={()=>share("save")}>
          <Text>{t("files.SaveAs")}</Text>
        </Button></If>
        <If when={platform.os==="android" || platform.os==="ios"}><Button class="min-h-11" disabled={busy()} onPress={()=>share("folder")}><Text>{t("files.SaveFolder")}</Text></Button></If>
        <If when={props.image}><Button class="min-h-11" disabled={busy()} onPress={()=>share("copy")}>
          <Text>{t("files.Copy")}</Text>
        </Button></If>
        <If when={props.image && (platform.os==="android" || platform.os==="ios")}><Button class="min-h-11" disabled={busy()} onPress={()=>share("album")}>
          <Text>{t("files.Album")}</Text>
        </Button></If>
      </View>
      <If when={notice()}><Text>{notice()}</Text></If>
    </View>
  );
}
