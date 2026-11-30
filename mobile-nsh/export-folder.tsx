import {cleanup,signal,Text,View} from "nsh";
import {Button} from "nsh/base";
import {ExportFolder} from "pixeval/reader";

export function FolderSettings(){
  const folder=signal<Awaited<ReturnType<typeof ExportFolder.read>>|null>(null);
  const busy=signal(false),error=signal("");
  let active=true;
  cleanup(()=>{active=false;});
  async function update(action:"read"|"choose"|"forget"){
    if(busy())return;
    busy.set(true);error.set("");
    try{
      const previous=folder();
      const result=!previous||action==="read" ? await ExportFolder.read()
        : action==="choose" ? await ExportFolder.choose(previous.profile) : await ExportFolder.forget(previous.profile);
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
    <If when={error()}><Text>{error()}</Text></If>
  </View>;
}
