import {cleanup, List, platform, signal, Text, View} from "nsh";
import {AlertDialog, Button, Input, MenuButton, NavPage} from "nsh/base";
import {MobileSubscriptions} from "pixeval/reader";
import {t, type TranslationKey} from "nsh/i18n";
import type {Collection} from "./collections";

type State = Awaited<ReturnType<typeof MobileSubscriptions.list>>;
type Folder = State["folders"][number];
export type SubscriptionSpec = {target:string; source:number; kind:number; row?:string};
const sources = () => [t("subscriptions.Bookmarks"),t("subscriptions.Posted"),t("subscriptions.Series")];
const kinds = () => [t("subscriptions.Art"),t("subscriptions.Manga"),t("subscriptions.Novels")];
const status:Record<string,TranslationKey> = {Fetching:"subscriptions.Fetching",Completed:"subscriptions.Completed",Failed:"subscriptions.Failed",Cancelled:"subscriptions.Cancelled"};
const transfers:Record<string,TranslationKey> = {queued:"queue.Queued",running:"queue.Running",pending:"queue.Processing",paused:"queue.Paused",cancelled:"queue.Cancelled",error:"queue.Failed",completed:"queue.Completed"};

export function subscriptionFor(list?:Collection):SubscriptionSpec|undefined {
  if (!list) return undefined;
  const types:Partial<Record<Collection["source"],[number,number]>> = {
    illustrations:[1,0],manga:[1,1],novels:[1,2],"bookmarked-art":[0,0],"bookmarked-novels":[0,2],
    "manga-series":[2,1],"novel-series":[2,2],
  };
  const pair = types[list.source];
  return pair ? {target:list.id,source:pair[0],kind:pair[1]} : undefined;
}

function SourceEditor(props:{initial:SubscriptionSpec; save:(value:SubscriptionSpec) => void; close:()=>void; busy:boolean}) {
  const target=signal(props.initial.target), source=signal(props.initial.source), kind=signal(props.initial.kind);
  return <View class="gap-2">
    <Input accessibilityLabel={t("subscriptions.SourceId")} testID="subscription-target" keyboardType="number-pad" placeholder={t("subscriptions.IdHint")} value={target()} onChange={({value})=>target.set(value)}/>
    <MenuButton class="min-h-11" accessibilityLabel={t("subscriptions.Source",{source:sources()[source()]})}
      items={sources().map((label,i)=>({id:String(i),label,checked:source()===i}))}
      onSelect={({id})=>{source.set(Number(id)); if (source()===2 && kind()===0) kind.set(1);}}><Text>{sources()[source()]}</Text></MenuButton>
    <MenuButton class="min-h-11" accessibilityLabel={t("subscriptions.Type",{kind:kinds()[kind()]})}
      items={kinds().map((label,i)=>({id:String(i),label,checked:kind()===i})).filter(x=>source()!==2 || x.id!=="0")}
      onSelect={({id})=>kind.set(Number(id))}><Text>{kinds()[kind()]}</Text></MenuButton>
    <If when={props.initial.row}><Text>{t("subscriptions.MoveHint")}</Text></If>
    <View class="flex-row flex-wrap gap-2"><Button class="min-h-11" disabled={props.busy} onPress={props.close}><Text>{t("subscriptions.Cancel")}</Text></Button>
      <Button class="min-h-11" disabled={props.busy || !target().trim()} onPress={()=>props.save({row:props.initial.row,target:target().trim(),source:source(),kind:kind()})}><Text>{t("subscriptions.Save")}</Text></Button></View>
  </View>;
}

export function Subscriptions(props:{initial?:SubscriptionSpec}) {
  const state=signal<State|null>(null), editor=signal<SubscriptionSpec|null>(props.initial??null), expanded=signal("");
  const error=signal(""), notice=signal(""), busy=signal(false), interval=signal(""), setting=signal(false);
  let active=true, timer:ReturnType<typeof setTimeout>|undefined;
  cleanup(()=>{active=false;clearTimeout(timer);});
  async function update(action?:()=>Promise<void>) {
    if(busy()) return;
    clearTimeout(timer); busy.set(true); error.set("");
    try {
      if(action) await action();
      const value=await MobileSubscriptions.list(expanded()||null);
      if(active) {state.set(value); if(!setting()) interval.set(value.interval);}
    }catch(e){if(active) error.set(String(e));}
    finally{
      if(active) {
        busy.set(false);
        if(state()?.running && !editor() && !setting()) timer=setTimeout(()=>void update(),1800);
      }
    }
  }
  async function save(spec:SubscriptionSpec) {
    await update(async()=>{
      await MobileSubscriptions.save(state()!.profile,spec.row??null,spec.target,spec.source,spec.kind);
      if(active) {editor.set(null); notice.set(t("subscriptions.Saved"));}
    });
  }
  const groupCommands=[
    {id:"pause",label:t("subscriptions.PauseGroup"),states:["queued","running"]},
    {id:"resume",label:t("subscriptions.ResumeGroup"),states:["paused"]},
    {id:"cancel",label:t("subscriptions.CancelGroup"),states:["queued","running","pending","paused"]},
    {id:"reset",label:t("subscriptions.ResetGroup"),states:["error","cancelled","completed"]},
  ];
  async function changeFolder(folder:Folder,command:string){
    const action=groupCommands.find(c=>c.id===command);
    if(!action)return;
    const ids=folder.items.filter(i=>action.states.includes(i.state)).map(i=>i.id);
    const profile=state()!.profile;
    await update(async()=>{
      if(command==="cancel"||command==="reset"){
        const answer=await AlertDialog.show({title:t(command==="reset"?"subscriptions.ResetPrompt":"subscriptions.CancelPrompt"),closeOnEscape:true,
          description:t(command==="reset"?"subscriptions.ResetBody":"subscriptions.CancelBody",{count:ids.length}),
          actions:[{id:"keep",label:t("subscriptions.Back"),role:"cancel"},{id:"confirm",label:action.label,role:"destructive"}]});
        if(!active||answer.action!=="confirm")return;
      }
      const count=await MobileSubscriptions.changeFolder(profile,folder.row,ids,command);
      if(active)notice.set(t("subscriptions.GroupResult",{done:count,skipped:ids.length-count}));
    });
  }
  async function sync(row:string|null) {
    await update(async()=>{
      const added=await MobileSubscriptions.sync(state()!.profile,row);
      if(active) notice.set(added?t("subscriptions.Submitted"):t("subscriptions.Duplicate"));
    });
  }
  async function remove(folder:Folder) {
    const answer=await AlertDialog.show({title:t("subscriptions.UnsubscribePrompt"),description:t("subscriptions.UnsubscribeBody"),closeOnEscape:true,
      actions:[{id:"keep",label:t("subscriptions.Keep"),role:"cancel"},{id:"remove",label:t("subscriptions.Remove"),role:"destructive"}]});
    if(answer.action==="remove" && active) await update(()=>MobileSubscriptions.remove(state()!.profile,folder.row));
  }
  void update();
  return <NavPage title={t("shell.Subscriptions")}><View class="flex-1 gap-2 p-3">
    <If when={error()}><Text>{error()}</Text></If><If when={notice()}><Text>{notice()}</Text></If>
    <If when={!state()}><Button class="min-h-11" disabled={busy()} onPress={()=>update()}><Text>{busy()?t("subscriptions.Reading"):t("subscriptions.Reload")}</Text></Button></If>
    <If when={state() && editor()}><SourceEditor initial={editor()!} busy={busy()} save={save} close={()=>editor.set(null)}/></If>
    <If when={state() && !editor()}>
      <View class="flex-row flex-wrap gap-2"><Button class="min-h-11" disabled={busy()} onPress={()=>editor.set({target:"",source:1,kind:0})}><Text>{t("subscriptions.Add")}</Text></Button>
        <Button class="min-h-11" disabled={busy() || !state()!.signedIn} onPress={()=>sync(null)}><Text>{t("subscriptions.SyncAll")}</Text></Button>
        <Button class="min-h-11" disabled={busy()} onPress={()=>update()}><Text>{t("subscriptions.Refresh")}</Text></Button>
        <Button class="min-h-11" disabled={busy()} onPress={()=>{setting.set(!setting());interval.set(state()!.interval);}}><Text>{t("subscriptions.Settings")}</Text></Button></View>
      <If when={setting()}><View class="gap-2">
        <Text>{t("subscriptions.ForegroundHelp")}</Text>
        <If when={platform.os === "android"}><Text>{t("queue.BackgroundSchedule")}</Text></If>
        <Input accessibilityLabel={t("subscriptions.Interval")} keyboardType="number-pad" value={interval()} onChange={({value})=>interval.set(value)}/>
        <View class="flex-row flex-wrap gap-2"><Each of={[true,false]}>{enabled=><Button class="min-h-11" disabled={busy()}
          onPress={()=>update(async()=>{await MobileSubscriptions.configure(state()!.profile,enabled(),state()!.backgroundEnabled,interval());if(active)setting.set(false);})}>
          <Text>{enabled()?t("subscriptions.Enable"):t("subscriptions.Disable")}</Text></Button>}</Each></View>
        <If when={platform.os === "android"}><Button class="min-h-11" disabled={busy()}
          onPress={()=>update(async()=>{await MobileSubscriptions.configure(state()!.profile,state()!.enabled,!state()!.backgroundEnabled,interval());if(active)setting.set(false);})}>
          <Text>{state()!.backgroundEnabled?t("queue.DisableBackgroundSync"):t("queue.EnableBackgroundSync")}</Text>
        </Button></If>
      </View></If>
      <Text>{state()!.enabled?t("subscriptions.Every",{seconds:state()!.interval}):t("subscriptions.Off")}</Text>
      <If when={platform.os === "android"}><Text>{state()!.backgroundEnabled?t("queue.BackgroundEnabled"):t("queue.BackgroundDisabled")}</Text></If>
      <Text>{state()!.lastSynced ? t("queue.LastSync", {time:state()!.lastSynced}) : t("queue.NeverSynced")}</Text>
      <Text>{t("queue.PendingSyncs", {count:state()!.pendingSyncs})}</Text>
      <If when={!state()!.signedIn}><Text>{t("subscriptions.Guest")}</Text></If>
      <If when={!state()!.folders.length}><Text>{t("subscriptions.Empty")}</Text></If>
      <List each={state()!.folders} keyExtractor={f=>f.row} estimatedItemSize={140} style={{flex:1}}>
        {folder=><View class="gap-1">
          <Button class="min-h-11" disabled={busy()} accessibilityLabel={t("subscriptions.Expand",{id:folder().target||folder().row})}
            onPress={()=>{expanded.set(expanded()===folder().row?"":folder().row);void update();}}>
            <Text>{folder().retained?t("subscriptions.Removed",{title:folder().title}):`${sources()[folder().source]} · ${kinds()[folder().kind]} · ${folder().target}`}</Text>
            <If when={folder().title && !folder().retained}><Text>{folder().title}</Text></If>
          </Button>
          <Text>{t("subscriptions.Progress",{status:t(status[folder().status]??"subscriptions.Idle"),added:folder().fetched,done:folder().completed,total:folder().total,errors:folder().errors})}</Text>
          <If when={!folder().retained}><View class="flex-row flex-wrap gap-2">
            <Button class="min-h-11" disabled={busy() || !state()!.signedIn} onPress={()=>sync(folder().row)}><Text>{t("subscriptions.SyncOne")}</Text></Button>
            <Button class="min-h-11" disabled={busy()} onPress={()=>editor.set({row:folder().row,target:folder().target,source:folder().source,kind:folder().kind})}><Text>{t("subscriptions.Edit")}</Text></Button>
            <Button class="min-h-11" disabled={busy()} accessibilityLabel={t("subscriptions.RemoveSource", {id: folder().target})} onPress={()=>remove(folder())}><Text>{t("subscriptions.Remove")}</Text></Button></View></If>
          <If when={expanded()===folder().row && folder().items.length}><MenuButton class="min-h-11" disabled={busy()}
            accessibilityLabel={t("subscriptions.FolderActions")} items={groupCommands.filter(c=>folder().items.some(i=>c.states.includes(i.state))).map(({id,label})=>({id,label}))}
            onSelect={({id})=>changeFolder(folder(),id)}><Text>{t("subscriptions.GroupActions")}</Text></MenuButton></If>
          <If when={expanded()===folder().row}><Each of={folder().items} key={item=>item.id}>{item=><View>
            <Text>{`${item().title} · ${t(transfers[item().state])} · ${item().progress}%`}</Text>
            <If when={item().error}><Text>{item().error}</Text></If>
            <If when={["queued","running","paused","error","cancelled"].includes(item().state)}>
              <Button class="min-h-11" disabled={busy()} onPress={()=>update(()=>MobileSubscriptions.changeTask(state()!.profile,folder().row,item().id,
                item().state==="paused"?"resume":item().state==="error"||item().state==="cancelled"?"retry":"pause"))}>
                <Text>{item().state==="paused"?t("queue.Resume"):item().state==="error"||item().state==="cancelled"?t("shell.Retry"):t("queue.Pause")}</Text></Button>
            </If></View>}</Each></If>
        </View>}
      </List>
    </If>
  </View></NavPage>;
}
