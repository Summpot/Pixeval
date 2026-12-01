import {cleanup, List, platform, signal, Text, View} from "nsh";
import {AlertDialog, MenuButton, NavPage} from "nsh/base";
import {MobileSubscriptions} from "pixeval/reader";
import {t, type TranslationKey} from "nsh/i18n";
import {AppButton, IconButton} from "./ui/button";
import {Badge, Chip} from "./ui/chip";
import {EmptyState, ErrorBanner, NoticeBar, SettingSwitchRow} from "./ui/controls";
import {TextField} from "./ui/input";
import {BottomSheet} from "./ui/sheet";
import {Card, Divider} from "./ui/surface";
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

function SourceEditor(props:{initial:SubscriptionSpec; save:(value:SubscriptionSpec)=>void; close:()=>void; busy:boolean; error:string}) {
  const target=signal(props.initial.target), source=signal(props.initial.source), kind=signal(props.initial.kind);
  return <BottomSheet open title={t(props.initial.row?"subscriptions.Edit":"subscriptions.Add")} testID="subscription-editor"
    onOpenChange={open=>{if(!open && !props.busy) props.close();}}
    footer={<AppButton variant="primary" label={t("subscriptions.Save")} disabled={props.busy || !target().trim()}
      onPress={()=>props.save({row:props.initial.row,target:target().trim(),source:source(),kind:kind()})}/>}>
    <TextField label={t("subscriptions.SourceId")} testID="subscription-target" keyboardType="number-pad"
      placeholder={t("subscriptions.IdHint")} value={target()} onChange={({value})=>target.set(value)}/>
    <Text class="font-semibold text-card-foreground">{t("subscriptions.Source",{source:sources()[source()]})}</Text>
    <View class="flex-row flex-wrap gap-2"><Each of={sources()}>{(label,i)=>
      <Chip label={label()} selected={source()===i()} onPress={()=>{
        source.set(i()); if(source()===2 && kind()===0) kind.set(1);
      }}/>
    }</Each></View>
    <Text class="font-semibold text-card-foreground">{t("subscriptions.Type",{kind:kinds()[kind()]})}</Text>
    <View class="flex-row flex-wrap gap-2"><Each of={kinds()}>{(label,i)=>
      <If when={source()!==2 || i()!==0}><Chip label={label()} testID={"subscription-kind-"+i()}
        selected={kind()===i()} onPress={()=>kind.set(i())}/></If>
    }</Each></View>
    <If when={props.initial.row}><Text class="text-muted-foreground">{t("subscriptions.MoveHint")}</Text></If>
    <If when={props.error}><ErrorBanner message={props.error}/></If>
  </BottomSheet>;
}

export function Subscriptions(props:{initial?:SubscriptionSpec}) {
  const state=signal<State|null>(null), editor=signal<SubscriptionSpec|null>(props.initial??null), expanded=signal("");
  const error=signal(""), notice=signal(""), busy=signal(false), interval=signal(""), setting=signal(false);
  const foreground=signal(false), background=signal(false);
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
  function configure() {
    const saved=state()!;
    interval.set(saved.interval); foreground.set(saved.enabled); background.set(saved.backgroundEnabled);
    error.set(""); setting.set(true);
  }
  function closeForm() {
    editor.set(null); setting.set(false); error.set(""); void update();
  }
  function edit(value:SubscriptionSpec) {
    error.set(""); editor.set(value);
  }
  const progress = (folder:Folder) => t("subscriptions.Progress", {
    status:t(status[folder.status]??"subscriptions.Idle"),added:folder.fetched,
    done:folder.completed,total:folder.total,errors:folder.errors
  });
  void update();
  return <NavPage title={t("shell.Subscriptions")}><View class="flex-1 bg-background">
    <If when={!state()}><View class="gap-2 p-4">
      <If when={error()}><ErrorBanner message={error()}/></If>
      <AppButton label={busy()?t("subscriptions.Reading"):t("subscriptions.Reload")} disabled={busy()} onPress={()=>update()}/>
    </View></If>
    <If when={state()}><List each={state()!.folders} keyExtractor={f=>f.row} estimatedItemSize={146}
      class="flex-1" contentClass="p-3" testID="subscription-list"
      header={()=><View class="gap-2 pb-3">
        <Card testID="subscription-overview">
          <View class="flex-row flex-wrap items-center justify-between gap-2">
            <Text role="header" class="text-lg font-semibold text-card-foreground">{t("subscriptionUi.Overview")}</Text>
            <Badge label={state()!.running?t("subscriptions.Fetching"):t("subscriptions.Idle")} tone={state()!.running?"primary":"neutral"}/>
          </View>
          <Text class="text-card-foreground">{state()!.lastSynced?t("queue.LastSync",{time:state()!.lastSynced}):t("queue.NeverSynced")}</Text>
          <Text testID="subscription-pending" class="font-semibold text-card-foreground">{t("queue.PendingSyncs",{count:state()!.pendingSyncs})}</Text>
          <Text class="text-sm text-muted-foreground">{state()!.enabled?t("subscriptions.Every",{seconds:state()!.interval}):t("subscriptions.Off")}</Text>
          <If when={platform.os==="android"}><Text class="text-sm text-muted-foreground">{state()!.backgroundEnabled?t("queue.BackgroundEnabled"):t("queue.BackgroundDisabled")}</Text></If>
          <View class="flex-row flex-wrap gap-2">
            <AppButton variant="primary" icon="refresh" label={t("subscriptions.SyncAll")} disabled={busy() || !state()!.signedIn} onPress={()=>sync(null)}/>
            <AppButton icon="plus" label={t("subscriptions.Add")} disabled={busy()} onPress={()=>edit({target:"",source:1,kind:0})}/>
            <IconButton icon="settings" accessibilityLabel={t("subscriptions.Settings")} disabled={busy()} onPress={configure}/>
            <IconButton icon="refresh" accessibilityLabel={t("subscriptions.Refresh")} disabled={busy()} onPress={()=>update()}/>
          </View>
        </Card>
        <If when={!state()!.signedIn}><NoticeBar message={t("subscriptions.Guest")}/></If>
        <If when={notice()}><NoticeBar message={notice()}/></If>
        <If when={error() && !editor() && !setting()}><ErrorBanner message={error()}/></If>
      </View>}
      empty={()=><EmptyState icon="folder" title={t("subscriptions.Empty")}/>}>
      {folder=><Card class="mb-2" testID={"subscription-folder-"+folder().row}>
        <AppButton variant="ghost" class="justify-start" icon={expanded()===folder().row?"chevron-down":"chevron-right"} disabled={busy()}
          accessibilityState={{expanded:expanded()===folder().row}} accessibilityLabel={t("subscriptions.Expand",{id:folder().target||folder().row})}
          onPress={()=>{expanded.set(expanded()===folder().row?"":folder().row);void update();}}>
          <View class="flex-1 gap-1"><Text class="font-semibold text-card-foreground">{folder().retained?t("subscriptions.Removed",{title:folder().title}):
            sources()[folder().source]+" · "+kinds()[folder().kind]+" · "+folder().target}</Text>
            <If when={folder().title && !folder().retained}><Text class="text-sm text-muted-foreground">{folder().title}</Text></If>
          </View>
        </AppButton>
        <Text class="text-sm text-muted-foreground">{progress(folder())}</Text>
        <If when={expanded()===folder().row}>
          <Divider/>
          <If when={!folder().retained}><View class="flex-row flex-wrap gap-2">
            <AppButton icon="refresh" label={t("subscriptions.SyncOne")} disabled={busy() || !state()!.signedIn} onPress={()=>sync(folder().row)}/>
            <AppButton icon="edit" label={t("subscriptions.Edit")} disabled={busy()} onPress={()=>edit({row:folder().row,target:folder().target,source:folder().source,kind:folder().kind})}/>
            <IconButton icon="trash" accessibilityLabel={t("subscriptions.RemoveSource",{id:folder().target})} disabled={busy()} onPress={()=>remove(folder())}/>
          </View></If>
          <If when={folder().items.length}><MenuButton class="min-h-11 rounded-xl bg-secondary p-2" disabled={busy()}
            accessibilityLabel={t("subscriptions.FolderActions")} items={groupCommands.filter(c=>folder().items.some(i=>c.states.includes(i.state))).map(({id,label})=>({id,label}))}
            onSelect={({id})=>changeFolder(folder(),id)}><Text class="text-secondary-foreground">{t("subscriptions.GroupActions")}</Text></MenuButton></If>
          <Each of={folder().items} key={item=>item.id}>{item=><View class="gap-1 py-2">
            <Text class="text-card-foreground">{item().title+" · "+t(transfers[item().state])+" · "+item().progress+"%"}</Text>
            <If when={item().error}><ErrorBanner message={item().error!}/></If>
            <If when={["queued","running","paused","error","cancelled"].includes(item().state)}>
              <AppButton variant="outline" disabled={busy()}
                label={item().state==="paused"?t("queue.Resume"):item().state==="error"||item().state==="cancelled"?t("shell.Retry"):t("queue.Pause")}
                onPress={()=>update(()=>MobileSubscriptions.changeTask(state()!.profile,folder().row,item().id,
                  item().state==="paused"?"resume":item().state==="error"||item().state==="cancelled"?"retry":"pause"))}/>
            </If>
          </View>}</Each>
        </If>
      </Card>}
    </List></If>
    <If when={state() && editor()}><SourceEditor initial={editor()!} busy={busy()} error={error()} save={save} close={closeForm}/></If>
    <If when={state() && setting()}><BottomSheet open title={t("subscriptions.Settings")} testID="subscription-settings"
      onOpenChange={open=>{if(!open && !busy()) closeForm();}}
      footer={<AppButton variant="primary" testID="subscription-settings-apply" label={t("reader.Apply")} disabled={busy()} onPress={()=>update(async()=>{
        await MobileSubscriptions.configure(state()!.profile,foreground(),background(),interval());
        if(active) setting.set(false);
      })}/>}>
      <SettingSwitchRow label={t("subscriptionUi.Foreground")} checked={foreground()} onChange={value=>foreground.set(value)}
        testID="subscription-foreground" description={t("subscriptions.ForegroundHelp")}/>
      <If when={platform.os==="android"}><SettingSwitchRow label={t("subscriptionUi.Background")}
        checked={background()} onChange={value=>background.set(value)} testID="subscription-background" description={t("queue.BackgroundSchedule")}/></If>
      <TextField label={t("subscriptions.Interval")} keyboardType="number-pad" value={interval()} onChange={({value})=>interval.set(value)}/>
      <If when={error()}><ErrorBanner message={error()}/></If>
    </BottomSheet></If>
  </View></NavPage>;
}
