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
        if (active) notice.set(result.written ? `已保存到 ${folder.name} · ${result.name}` : `已保留同名文件 · ${result.name}`);
        return;
      }
      const file = await props.file();
      if (!active) return;
      if(action==="folder" && folder){
        const name=await ExportFolder.append(folder.profile,file);
        if(active)notice.set(`已保存到 ${folder.name} · ${name}`);
      } else if(action==="album"){
        await DocumentExport.album(file);
        if(active)notice.set("已保存到 Pictures/Pixeval");
      } else if(action==="copy"){
        await DocumentExport.copyImage(file);
        if(active)notice.set("已请求复制图片");
      } else if (action==="save") {
        const written = await DocumentExport.save(file);
        Diagnostics.event(written?"file-saved":"file-save-cancelled");
        if (active && written) notice.set("已保存到所选位置");
      } else await Share.show({ title, files: [file], anchor });
    } catch (failure) {
      Diagnostics.event("file-action-failed");
      if (active) await AlertDialog.show({
        title: action==="copy" ? "无法复制图片" : action==="album" ? "无法存入相册" : action==="folder"||action==="save" ? "无法保存文件" : "无法分享文件",
        description: (failure as { code?: string })?.code === "ENOENT"
          ? "作品文件已移除或移动"
          : failure instanceof Error ? failure.message : String(failure),
        actions: [{ id: "close", label: "关闭" }],
      });
    } finally {
      if (active) busy.set(false);
    }
  }
  return (
    <View class="gap-1">
      <View class="flex-row flex-wrap gap-1" ref={anchor}>
        <If when={available()}><Button class="min-h-11 min-w-20 items-center justify-center" disabled={busy()} onPress={()=>share()}>
          <Text>{busy() ? "正在分享…" : props.label}</Text>
        </Button></If>
        <If when={platform.os==="android"}><Button class="min-h-11" disabled={busy()} onPress={()=>share("save")}>
          <Text>另存到文件</Text>
        </Button><Button class="min-h-11" disabled={busy()} onPress={()=>share("folder")}><Text>存到授权目录</Text></Button></If>
        <If when={props.image}><Button class="min-h-11" disabled={busy()} onPress={()=>share("copy")}>
          <Text>复制图片</Text>
        </Button></If>
        <If when={props.image && platform.os==="android"}><Button class="min-h-11" disabled={busy()} onPress={()=>share("album")}>
          <Text>存入系统相册</Text>
        </Button></If>
      </View>
      <If when={notice()}><Text>{notice()}</Text></If>
    </View>
  );
}
