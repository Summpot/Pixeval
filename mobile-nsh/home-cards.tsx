import { t } from "nsh/i18n";
import {cleanup,effect,PanResponder,Scroll,signal,Text,View,windowSize} from "nsh";
import {Button,Input,NavPage} from "nsh/base";
import {Discovery,DiscoveryCover,HomeCards,MobileAccounts} from "pixeval/reader";
import {ShareFile} from "./share-file";
import {EditorActions} from "./editor-actions";
import {type LinkTarget} from "./pixiv-links";

type Saved=Awaited<ReturnType<typeof HomeCards.list>>;
export type HomeCard=Saved["layout"]["cards"][number];
type Item=Awaited<ReturnType<typeof Discovery.next>>["items"][number];
const cardKeys: Record<string, Parameters<typeof t>[0]> = {
  WorkRecommended: "home.WorkRecommended",
  WorkBookmarks: "home.WorkBookmarks",
  WorkRanking: "home.WorkRanking",
  WorkNew: "navigation.WorkNew",
  WorkFollowing: "navigation.WorkFollowing",
  WorkMyPixiv: "navigation.WorkMyPixiv",
  WorkRelated: "home.WorkRelated",
  SingleSeries: "home.SingleSeries",
  WorkPosts: "home.WorkPosts",
  WorkSearch: "home.WorkSearch",
  UserRecommended: "navigation.UserRecommended",
  UserSearch: "home.UserSearch",
  UserFollowing: "home.UserFollowing",
  UserFollower: "navigation.UserFollower",
  UserMyPixiv: "navigation.UserMyPixiv",
  Spotlight: "navigation.Spotlight",
  SingleImage: "home.SingleImage",
  SingleNovel: "home.SingleNovel",
  SingleUser: "home.SingleUser",
};
export function cardName(kind: string) { return cardKeys[kind] ? t(cardKeys[kind]) : kind; }
const changes=signal(0);
const rankKeys = [
  "rank.Day", "rank.Week", "rank.Month", "rank.Men",
  "rank.Women", "rank.MangaDay", "rank.MangaWeek", "rank.MangaMonth",
  "rank.Original", "rank.Rookie", "rank.R18Day", "rank.R18Men",
  "rank.R18Women", "rank.R18Week", "rank.R18GWeek", "rank.AiDay",
  "rank.AiR18Day", "rank.AiWeek", "rank.AiR18Week"
] as const;
const newCard=(kind:string,row:number):HomeCard=>({kind,row,column:0,rows:1,columns:1,work:0,simple:0,privacy:0,rank:0,
  user:"",entry:"",series:"",search:"",tag:"",specified:false,date:"",color:0});
type Open={open:(target:LinkTarget)=>void;article:(title:string,url:string)=>void;list:(card:HomeCard)=>void};

function CardPreview(props:Open & {card:HomeCard;uid:string;initial:boolean}){
  const items=signal<Item[]>([]),loading=signal(false),attempted=signal(false),error=signal("");
  let live=true,handle:number|undefined;
  cleanup(()=>{live=false;if(handle!==undefined)Discovery.close(handle);});
  async function preview(){
    if(!props.uid || loading())return;
    loading.set(true);error.set("");
    try{
      const feed=await HomeCards.open(props.uid,props.card);
      if(!live){Discovery.close(feed);return;}
      handle=feed;
      const page=await Discovery.next(props.uid,feed), hidden=new Set((await Discovery.filterWorks(feed)).hidden);
      if(live)items.set(page.items.filter(item=>!hidden.has(item.kind+":"+item.id)).slice(0,4));
    }catch(e){if(live)error.set(String(e));}
    finally{if(handle!==undefined){Discovery.close(handle);handle=undefined;}if(live){loading.set(false);attempted.set(true);}}
  }
  if(props.initial&&props.uid)void preview();
  function choose(item:Item){if(item.kind==="spotlight"){if(item.article)props.article(item.title,item.article);}else props.open({kind:item.kind,id:item.id});}
  return <View class="gap-1 rounded-lg border p-2">
    <Button class="min-h-11" onPress={()=>props.list(props.card)}><Text class="font-semibold">{cardName(props.card.kind)}</Text></Button>
    <If when={props.card.search||props.card.tag}><Text>{props.card.search||props.card.tag}</Text></If>
    <Each of={items()} key={i=>i.kind+":"+i.id}>{item=><Button class="min-h-11 flex-row items-center gap-2" onPress={()=>choose(item())}>
      <If when={item().cover}><View class="w-12 h-12"><DiscoveryCover url={item().cover!}/></View></If><Text class="flex-1">{item().title}</Text>
    </Button>}</Each>
    <If when={loading()}><Text>{t("home.Reading")}</Text></If>
    <If when={error()}><Text>{error()}</Text></If>
    <If when={attempted()&&!error()&&!loading()&&!items().length}><Text>{t("home.Empty")}</Text></If>
    <If when={props.uid&&!loading()&&(!attempted()||!!error())}><Button class="min-h-11" onPress={preview}><Text>{error()?t("home.Retry"):t("home.Load")}</Text></Button></If>
  </View>;
}

export function HomeFeed(props:Open & {edit:()=>void;profile:string}){
  const data=signal<Saved|null>(null),uid=signal(""),failure=signal("");
  const availableWidth = signal(0);
  function cardWidth(): number | "100%" {
    const {width, height} = windowSize();
    if (Math.min(width, height) < 600) return "100%";
    const available = availableWidth();
    const gap = 8;
    const columns = Math.max(1, Math.floor((available + gap) / (320 + gap)));
    return columns === 1 ? "100%" : Math.floor((available - (columns - 1) * gap) / columns);
  }
  let version=0;cleanup(()=>{++version;});
  effect(()=>{changes();props.profile;const run=++version;data.set(null);failure.set("");
    void Promise.all([HomeCards.list(),MobileAccounts.list()]).then(([value,accounts])=>{
      if(run===version){uid.set(accounts.activeUid??"");data.set(value);}
    }).catch(e=>{if(run===version)failure.set(String(e));});});
  return <View class="gap-2"><Button class="min-h-11" onPress={props.edit}><Text>{t("shell.EditCards")}</Text></Button>
    <If when={failure()}><Text>{failure()}</Text></If>
    <If when={data()&&!uid()}><Text>{t("home.SignIn")}</Text></If>
    <View class="flex-row flex-wrap gap-2" onLayout={({bounds}) => availableWidth.set(bounds.size.width)}>
      <Each of={data()?.layout.cards??[]}>{(card,index)=>
      <View testID={`home-preview-${index()}`} style={{width:cardWidth()}}>
        <CardPreview {...props} card={card()} uid={uid()} initial={index()<3}/>
      </View>}</Each></View>
  </View>;
}

type ChoiceField = "work" | "simple" | "privacy" | "rank";
type HomeMenu = number | "add" | ChoiceField;

function Parameters(props:{card:HomeCard;flags:number;set:(c:HomeCard)=>void;menu:HomeMenu|null;toggle:(key:ChoiceField)=>void;close:()=>void}){
  const change=<K extends keyof HomeCard>(k:K,v:HomeCard[K])=>props.set({...props.card,[k]:v});
  const select=(flag:number,k:ChoiceField,name:string,choices:string[]) =>
    <If when={props.flags&flag}><EditorActions title={name+" · "+choices[props.card[k]]} name={name+" · "+choices[props.card[k]]}
      items={choices.map((label,i)=>({label,id:String(i),checked:i===props.card[k]}))}
      open={props.menu===k} toggle={()=>props.toggle(k)} choose={id=>{props.close();change(k,Number(id));}}/></If>;
  const field=(flag:number,k:"user"|"series"|"entry"|"search"|"tag"|"date",label:string)=>
    <If when={props.flags&flag}><Input class="min-h-11" testID={"home-"+k} accessibilityLabel={label} placeholder={label}
      value={props.card[k]} onChange={({value})=>change(k,value)}/></If>;
  return <View class="gap-1">
    {select(1,"work",t("home.WorkType"),[t("subscriptions.Art"),t("subscriptions.Manga"),t("subscriptions.Novels")])}{select(2,"simple",t("home.WorkType"),[t("home.ArtManga"),t("subscriptions.Novels")])}
    {select(4,"privacy",t("home.Visibility"),[t("home.Public"),t("home.Private")])}{select(8,"rank",t("home.Ranking"),rankKeys.map(key => t(key)))}
    <If when={props.flags&16}><Button class="min-h-11" onPress={()=>change("specified",!props.card.specified)}><Text>{props.card.specified?t("home.FixedDate"):t("home.LatestDate")}</Text></Button>
      <If when={props.card.specified}>{field(16,"date",t("home.RankDate"))}</If></If>
    {field(32,"user",t("home.UserId"))}{field(64,"entry",t("home.WorkId"))}{field(128,"search",t("home.Query"))}{field(256,"tag",t("home.BookmarkTag"))}{field(512,"series",t("home.SeriesId"))}
  </View>;
}

function DragHandle(props:{move:(steps:number)=>void}){
  const drag=PanResponder.create({onStartShouldSetPanResponder:()=>true,onPanResponderRelease:(_,g)=>props.move(Math.round(g.dy/52))});
  return <View {...drag.panHandlers} class="min-h-11 min-w-11 items-center justify-center" accessibilityLabel={t("home.Drag")}><Text>↕</Text></View>;
}

export function EditHome(){
  const saved=signal<Saved|null>(null),cards=signal<HomeCard[]>([]),warnings=signal<string[]>([]),editing=signal(-1),notice=signal(""),busy=signal(false);
  const openMenu = signal<HomeMenu | null>(null);
  function toggle(key: HomeMenu) { openMenu.set(openMenu() === key ? null : key); }
  let active=true;cleanup(()=>{active=false;});
  async function run(action:()=>Promise<void>){if(busy())return;busy.set(true);notice.set("");
    try{await action();}catch(e){if(active)notice.set(String(e));}finally{if(active)busy.set(false);}}
  function draft(layout:Saved["layout"]){openMenu.set(null);cards.set(layout.cards);warnings.set(layout.warnings);editing.set(-1);}
  const load=()=>run(async()=>{const state=await HomeCards.list();if(active){saved.set(state);draft(state.layout);}});
  void load();
  function move(from:number,steps:number){const to=Math.max(0,Math.min(cards().length-1,from+steps));if(from===to)return;
    const next=[...cards()];next.splice(to,0,...next.splice(from,1));cards.set(next);editing.set(-1);}
  const modify=(index:number,card:HomeCard)=>cards.set(cards().map((old,i)=>i===index?card:old));
  return <NavPage title={t("shell.EditCards")} popOnBack={openMenu() === null}
    popOnSwipe={openMenu() === null} onBackPress={() => openMenu.set(null)}><Scroll class="flex-1" contentClass="gap-2 p-4">
    <If when={!saved()&&!busy()}><Button onPress={load}><Text>{t("home.Reload")}</Text></Button></If>
    <Each of={cards()}>{(card,index)=><View class="gap-1">
      <View class="flex-row gap-2 items-center"><DragHandle move={steps=>move(index(),steps)}/>
        <View class="flex-1"><EditorActions title={cardName(card().kind)} name={t("navigation.EditItem", {name: cardName(card().kind)})}
          open={openMenu()===index()} toggle={()=>toggle(index())}
          items={[{id:"edit",label:t("home.EditParams")},...(index()>0?[{id:"up",label:t("navigation.Up")}]:[]),...(index()+1<cards().length?[{id:"down",label:t("navigation.Down")}]:[]),{id:"remove",label:t("home.Remove")}]}
          choose={id=>{openMenu.set(null);const i=index();if(id==="up"||id==="down")move(i,id==="up"?-1:1);else if(id==="remove"){cards.set(cards().filter((_,j)=>j!==i));editing.set(-1);}else editing.set(editing()===i?-1:i);}}/></View></View>
    </View>}</Each>
    <If when={editing()>=0&&cards()[editing()]}><View class="gap-1"><Text>{t("home.Parameters", {name: cardName(cards()[editing()].kind)})}</Text>
      <Parameters card={cards()[editing()]} flags={saved()?.sources.find(d=>d.kind===cards()[editing()].kind)?.flags??0}
        menu={openMenu()} toggle={toggle} close={()=>openMenu.set(null)} set={card=>modify(editing(),card)}/>
      <Button onPress={()=>editing.set(-1)}><Text>{t("home.Finish")}</Text></Button></View></If>
    <Each of={warnings()}>{warning=><Text>{warning()}</Text>}</Each>
    <If when={saved()}><EditorActions name={t("home.Add")} title={t("home.Add")} open={openMenu()==="add"} toggle={()=>toggle("add")}
      items={saved()!.sources.map(d=>({id:d.kind,label:cardName(d.kind)}))}
      choose={id=>{openMenu.set(null);const row=cards().reduce((max,c)=>Math.max(max,c.row+c.rows),0);cards.set([...cards(),newCard(id,row)]);editing.set(cards().length-1);}}/>
      <Button class="min-h-11" disabled={busy()} onPress={()=>run(async()=>{const value=await HomeCards.importFile();if(active&&value)draft(value);})}><Text>{t("home.Import")}</Text></Button>
      <ShareFile label={t("home.Export")} title="home_page_cards.yaml" file={()=>HomeCards.exportFile()}/>
      <Button class="min-h-11" disabled={busy()} onPress={()=>run(async()=>{const value=await HomeCards.defaults();if(active)draft(value);})}><Text>{t("home.Restore")}</Text></Button>
      <Button class="min-h-11" disabled={busy()} onPress={()=>run(async()=>{const s=saved()!;const value=await HomeCards.save(s.profile,s.revision,cards());
        if(active){saved.set(value);draft(value.layout);changes.set(changes()+1);notice.set(t("home.Saved"));}})}><Text>{t("home.Save")}</Text></Button>
    </If>
  </Scroll><If when={notice()}><Text class="p-2" testID="home-notice">{notice()}</Text></If></NavPage>;
}
