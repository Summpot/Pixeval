import {cleanup,effect,Scroll,signal,Text,View} from "nsh";
import {Button,MenuButton,NavPage} from "nsh/base";
import {MobileNavigation} from "pixeval/reader";
import {t} from "nsh/i18n";
import {refreshLanguage} from "./ui-language";
import {ShareFile} from "./share-file";

type Saved=Awaited<ReturnType<typeof MobileNavigation.list>>;
type Menu=Saved["menu"];
type Entry=Menu["bar"][number];
type Zone="bar"|"more";
const pages = [
  "Home", "Search", "WorkRecommended", "WorkRanking", "WorkBookmarks", "WorkFollowing", "WorkMyPixiv",
  "WorkNew", "Series", "UserRecommended", "Spotlight", "UserFollowing", "UserFollower",
  "UserMyPixiv", "BrowsingHistory", "WatchLater", "Download", "Settings"
] as const;
function pageLabel(id: string) {
  const page = pages.find(page => page === id);
  return page ? t(`navigation.${page}`) : id;
}
const label = (entry: Entry) => entry.title && !entry.title.startsWith("$") ? entry.title : pageLabel(entry.page);
const changed=signal(0);
export function NavigationBar(props:{profile:string;go:(page:string)=>void;more:()=>void}){
  const entries=signal<Entry[]>([]);
  let generation=0;
  effect(()=>{changed();props.profile;void refreshLanguage();const own=++generation;entries.set([]);
    void MobileNavigation.list().then(value=>{if(own===generation)entries.set(value.menu.bar);}).catch(()=>{});});
  cleanup(()=>{++generation;});
  return <View class="flex-row justify-center gap-1">
    <Each of={entries()} key={e=>e.page}>{entry=><Button class="min-h-11 flex-1" accessibilityLabel={t("navigation.Action", {name: label(entry())})}
      onPress={()=>props.go(entry().page)}><Text class="truncate">{label(entry())}</Text></Button>}</Each>
    <Button class="min-h-11" onPress={props.more}><Text>{t("navigation.More")}</Text></Button>
  </View>;
}

export function NavigationMenu(props:{edit:boolean;go:(page:string)=>void;customize:()=>void}){
  const saved=signal<Saved|null>(null), draft=signal<Menu|null>(null), busy=signal(false), message=signal("");
  const failed=signal(false);
  let active=true;cleanup(()=>{active=false;});
  async function run(action:()=>Promise<void>){
    if(busy())return;busy.set(true);message.set("");failed.set(false);
    try{await action();}catch(e){if(active){failed.set(true);message.set(String(e));}}finally{if(active)busy.set(false);}
  }
  async function load(){
    await run(async()=>{const value=await MobileNavigation.list();if(active){saved.set(value);draft.set(value.menu);}});
  }
  if(props.edit)void load();
  else effect(()=>{changed();void Promise.resolve().then(load);});
  function change(zone:Zone,index:number,action:string){
    const old=draft();if(!old)return;
    const next:Menu={bar:[...old.bar],more:[...old.more],warnings:[]}, list=next[zone], selected=list[index];
    if(action==="up" && index>0)[list[index-1],list[index]]=[selected,list[index-1]];
    if(action==="down" && index+1<list.length)[list[index+1],list[index]]=[selected,list[index+1]];
    if(action==="other"){list.splice(index,1);next[zone==="bar"?"more":"bar"].push(selected);}
    if(action==="remove")list.splice(index,1);
    draft.set(next);
  }
  const addable=()=>saved()?.pages.filter(p=>![...(draft()?.bar??[]),...(draft()?.more??[])].some(e=>e.page===p))??[];
  return <NavPage title={props.edit?t("navigation.Edit"):t("navigation.MoreEntries")}><Scroll class="flex-1" contentClass="p-4 gap-2">
    <If when={!draft() && !busy()}><Button onPress={load}><Text>{t("navigation.Reload")}</Text></Button></If>
    <If when={draft() && !props.edit}>
      <Each of={draft()!.more} key={e=>e.page}>{entry=><Button class="min-h-11" accessibilityLabel={t("navigation.Action", {name: label(entry())})} onPress={()=>props.go(entry().page)}><Text>{label(entry())}</Text></Button>}</Each>
      <Button class="min-h-11" onPress={props.customize}><Text>{t("navigation.Edit")}</Text></Button>
    </If>
    <If when={draft() && props.edit}>
      <Each of={["bar","more"] as Zone[]}>{section=><View class="gap-1">
        <Text>{section()==="bar"?t("navigation.BarLimit"):t("navigation.MoreEntries")}</Text>
        <Each of={draft()![section()]} key={e=>e.page}>{(entry,index)=><MenuButton class="min-h-11"
          accessibilityLabel={t("navigation.EditItem", {name: label(entry())})} items={[
            ...(index()>0?[{id:"up",label:t("navigation.Up")}]:[]),...(index()+1<draft()![section()].length?[{id:"down",label:t("navigation.Down")}]:[]),
            ...(section()==="bar"||draft()!.bar.length<4?[{id:"other",label:section()==="bar"?t("navigation.ToMore"):t("navigation.ToBar")}]:[]),
            ...(entry().page!=="Settings"?[{id:"remove",label:t("navigation.Remove")}]:[])]}
          onSelect={({id})=>change(section(),index(),id)}><Text>{label(entry())}</Text></MenuButton>}</Each>
      </View>}</Each>
      <If when={addable().length}><MenuButton class="min-h-11" items={addable().map(id=>({id,label:pageLabel(id)}))}
        onSelect={({id})=>draft.set({...draft()!,more:[...draft()!.more,{page:id,title:""}]})}><Text>{t("navigation.Add")}</Text></MenuButton></If>
      <Each of={draft()!.warnings}>{warning=><Text>{warning()}</Text>}</Each>
      <Button class="min-h-11" disabled={busy()} onPress={()=>run(async()=>{
        const imported=await MobileNavigation.importFile();if(active && imported)draft.set(imported);
      })}><Text>{t("navigation.Import")}</Text></Button>
      <ShareFile label={t("navigation.Export")} title="navigation_menu.yaml" file={()=>MobileNavigation.exportFile()}/>
      <Button class="min-h-11" disabled={busy()} onPress={()=>run(async()=>{const defaults=await MobileNavigation.defaults();if(active)draft.set(defaults);})}><Text>{t("navigation.Restore")}</Text></Button>
      <Button class="min-h-11" disabled={busy()} onPress={()=>run(async()=>{
        const value=await MobileNavigation.save(saved()!.profile,saved()!.revision,draft()!);
        if(active){saved.set(value);draft.set(value.menu);changed.set(changed()+1);message.set(t("navigation.Saved"));}
      })}><Text>{t("navigation.Save")}</Text></Button>
    </If>
  </Scroll><If when={message()}><Text class="p-2" testID={failed()?"navigation-error":"navigation-notice"}>{message()}</Text></If></NavPage>;
}
