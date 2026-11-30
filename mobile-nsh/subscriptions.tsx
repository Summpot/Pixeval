import {cleanup, List, signal, Text, View} from "nsh";
import {AlertDialog, Button, Input, MenuButton, NavPage} from "nsh/base";
import {MobileSubscriptions} from "pixeval/reader";
import type {Collection} from "./collections";

type State = Awaited<ReturnType<typeof MobileSubscriptions.list>>;
type Folder = State["folders"][number];
export type SubscriptionSpec = {target:string; source:number; kind:number; row?:string};
const sources = ["收藏", "投稿", "系列"], kinds = ["插画", "漫画", "小说"];
const status:Record<string,string> = {Fetching:"正在同步",Completed:"同步完成",Failed:"同步失败",Cancelled:"同步已取消"};
const transfers:Record<string,string> = {queued:"排队中",running:"下载中",pending:"处理中",paused:"已暂停",cancelled:"已取消",error:"下载失败",completed:"已完成"};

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
    <Input accessibilityLabel="订阅来源 ID" testID="subscription-target" keyboardType="number-pad" placeholder="用户或系列 ID" value={target()} onChange={({value})=>target.set(value)}/>
    <MenuButton class="min-h-11" accessibilityLabel={`订阅来源 · ${sources[source()]}`}
      items={sources.map((label,i)=>({id:String(i),label,checked:source()===i}))}
      onSelect={({id})=>{source.set(Number(id)); if (source()===2 && kind()===0) kind.set(1);}}><Text>{sources[source()]}</Text></MenuButton>
    <MenuButton class="min-h-11" accessibilityLabel={`订阅类型 · ${kinds[kind()]}`}
      items={kinds.map((label,i)=>({id:String(i),label,checked:kind()===i})).filter(x=>source()!==2 || x.id!=="0")}
      onSelect={({id})=>kind.set(Number(id))}><Text>{kinds[kind()]}</Text></MenuButton>
    <If when={props.initial.row}><Text>更换来源后，原文件夹保留已排队任务和已下载文件。</Text></If>
    <View class="flex-row gap-2"><Button class="min-h-11" disabled={props.busy} onPress={props.close}><Text>取消</Text></Button>
      <Button class="min-h-11" disabled={props.busy || !target().trim()} onPress={()=>props.save({row:props.initial.row,target:target().trim(),source:source(),kind:kind()})}><Text>保存订阅</Text></Button></View>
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
      if(active) {editor.set(null); notice.set("订阅已保存");}
    });
  }
  const groupCommands=[
    {id:"pause",label:"暂停整组",states:["queued","running"]},
    {id:"resume",label:"恢复整组",states:["paused"]},
    {id:"cancel",label:"取消整组下载",states:["queued","running","pending","paused"]},
    {id:"reset",label:"重置整组下载",states:["error","cancelled","completed"]},
  ];
  async function changeFolder(folder:Folder,command:string){
    const action=groupCommands.find(c=>c.id===command);
    if(!action)return;
    const ids=folder.items.filter(i=>action.states.includes(i.state)).map(i=>i.id);
    const profile=state()!.profile;
    await update(async()=>{
      if(command==="cancel"||command==="reset"){
        const answer=await AlertDialog.show({title:action.label+"？",closeOnEscape:true,
          description:command==="reset"?"将重新下载 "+ids.length+" 项。已有成品可能被移除后重建。":"将停止此文件夹中的 "+ids.length+" 个传输。",
          actions:[{id:"keep",label:"返回",role:"cancel"},{id:"confirm",label:action.label,role:"destructive"}]});
        if(!active||answer.action!=="confirm")return;
      }
      const count=await MobileSubscriptions.changeFolder(profile,folder.row,ids,command);
      if(active)notice.set("已处理 "+count+" 项，跳过 "+(ids.length-count)+" 项");
    });
  }
  async function sync(row:string|null) {
    await update(async()=>{
      const added=await MobileSubscriptions.sync(state()!.profile,row);
      if(active) notice.set(added?"已提交同步请求":"已有相同的同步请求");
    });
  }
  async function remove(folder:Folder) {
    const answer=await AlertDialog.show({title:"取消此订阅？",description:"停止获取新作品。该文件夹中已排队的任务继续执行，已下载文件会保留。",closeOnEscape:true,
      actions:[{id:"keep",label:"保留订阅",role:"cancel"},{id:"remove",label:"取消订阅",role:"destructive"}]});
    if(answer.action==="remove" && active) await update(()=>MobileSubscriptions.remove(state()!.profile,folder.row));
  }
  void update();
  return <NavPage title="订阅下载"><View class="flex-1 gap-2 p-3">
    <If when={error()}><Text>{error()}</Text></If><If when={notice()}><Text>{notice()}</Text></If>
    <If when={!state()}><Button class="min-h-11" disabled={busy()} onPress={()=>update()}><Text>{busy()?"正在读取订阅…":"重新读取"}</Text></Button></If>
    <If when={state() && editor()}><SourceEditor initial={editor()!} busy={busy()} save={save} close={()=>editor.set(null)}/></If>
    <If when={state() && !editor()}>
      <View class="flex-row gap-2"><Button class="min-h-11" disabled={busy()} onPress={()=>editor.set({target:"",source:1,kind:0})}><Text>添加订阅</Text></Button>
        <Button class="min-h-11" disabled={busy() || !state()!.signedIn} onPress={()=>sync(null)}><Text>全部同步</Text></Button>
        <Button class="min-h-11" disabled={busy()} onPress={()=>update()}><Text>刷新</Text></Button>
        <Button class="min-h-11" disabled={busy()} onPress={()=>{setting.set(!setting());interval.set(state()!.interval);}}><Text>同步设置</Text></Button></View>
      <If when={setting()}><View class="gap-2">
        <Text>启用后在返回前台时检查更新，停留前台期间按间隔同步。</Text>
        <Input accessibilityLabel="同步间隔秒数" keyboardType="number-pad" value={interval()} onChange={({value})=>interval.set(value)}/>
        <View class="flex-row gap-2"><Each of={[true,false]}>{enabled=><Button class="min-h-11" disabled={busy()}
          onPress={()=>update(async()=>{await MobileSubscriptions.configure(state()!.profile,enabled(),interval());if(active)setting.set(false);})}>
          <Text>{enabled()?"启用前台同步":"关闭前台同步"}</Text></Button>}</Each></View>
      </View></If>
      <Text>{state()!.enabled?`前台同步间隔 · ${state()!.interval} 秒`:"前台自动同步已关闭"}</Text>
      <If when={!state()!.signedIn}><Text>当前资料可管理本地订阅，登录账号后可同步该账号的订阅。</Text></If>
      <If when={!state()!.folders.length}><Text>暂无订阅文件夹</Text></If>
      <List each={state()!.folders} keyExtractor={f=>f.row} estimatedItemSize={140} style={{flex:1}}>
        {folder=><View class="gap-1">
          <Button class="min-h-11" disabled={busy()} accessibilityLabel={`展开文件夹 ${folder().target||folder().row}`}
            onPress={()=>{expanded.set(expanded()===folder().row?"":folder().row);void update();}}>
            <Text>{folder().retained?`已取消的订阅 · ${folder().title}`:`${sources[folder().source]} · ${kinds[folder().kind]} · ${folder().target}`}</Text>
            <If when={folder().title && !folder().retained}><Text>{folder().title}</Text></If>
          </Button>
          <Text>{`${status[folder().status]??"待同步"} · 本轮新增 ${folder().fetched} · 已完成 ${folder().completed}/${folder().total} · 出错 ${folder().errors}`}</Text>
          <If when={!folder().retained}><View class="flex-row gap-2">
            <Button class="min-h-11" disabled={busy() || !state()!.signedIn} onPress={()=>sync(folder().row)}><Text>同步此项</Text></Button>
            <Button class="min-h-11" disabled={busy()} onPress={()=>editor.set({row:folder().row,target:folder().target,source:folder().source,kind:folder().kind})}><Text>编辑来源</Text></Button>
            <Button class="min-h-11" disabled={busy()} onPress={()=>remove(folder())}><Text>取消订阅</Text></Button></View></If>
          <If when={expanded()===folder().row && folder().items.length}><MenuButton class="min-h-11" disabled={busy()}
            accessibilityLabel="文件夹下载操作" items={groupCommands.filter(c=>folder().items.some(i=>c.states.includes(i.state))).map(({id,label})=>({id,label}))}
            onSelect={({id})=>changeFolder(folder(),id)}><Text>整组操作</Text></MenuButton></If>
          <If when={expanded()===folder().row}><Each of={folder().items} key={item=>item.id}>{item=><View>
            <Text>{`${item().title} · ${transfers[item().state]} · ${item().progress}%`}</Text>
            <If when={item().error}><Text>{item().error}</Text></If>
            <If when={["queued","running","paused","error","cancelled"].includes(item().state)}>
              <Button class="min-h-11" disabled={busy()} onPress={()=>update(()=>MobileSubscriptions.changeTask(state()!.profile,folder().row,item().id,
                item().state==="paused"?"resume":item().state==="error"||item().state==="cancelled"?"retry":"pause"))}>
                <Text>{item().state==="paused"?"恢复":item().state==="error"||item().state==="cancelled"?"重试":"暂停"}</Text></Button>
            </If></View>}</Each></If>
        </View>}
      </List>
    </If>
  </View></NavPage>;
}
