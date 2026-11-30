import {cleanup,effect,PanResponder,Scroll,signal,Text,View,windowSize} from "nsh";
import {Button,Input,MenuButton,NavPage} from "nsh/base";
import {Discovery,DiscoveryCover,HomeCards,MobileAccounts} from "pixeval/reader";
import {ShareFile} from "./share-file";
import {type LinkTarget} from "./pixiv-links";

type Saved=Awaited<ReturnType<typeof HomeCards.list>>;
export type HomeCard=Saved["layout"]["cards"][number];
type Item=Awaited<ReturnType<typeof Discovery.next>>["items"][number];
export const cardNames:Record<string,string>={WorkRecommended:"推荐作品",WorkBookmarks:"作品收藏",WorkRanking:"作品排行榜",WorkNew:"发现新作",
  WorkFollowing:"关注新作",WorkMyPixiv:"好 P 友作品",WorkRelated:"相关作品",SingleSeries:"指定系列",WorkPosts:"作者投稿",WorkSearch:"作品搜索",
  UserRecommended:"推荐画师",UserSearch:"画师搜索",UserFollowing:"关注的画师",UserFollower:"我的粉丝",UserMyPixiv:"好 P 友",Spotlight:"特辑",
  SingleImage:"指定插画",SingleNovel:"指定小说",SingleUser:"指定画师"};
const changes=signal(0);
const rankLabels=["日榜","周榜","月榜","男性喜爱","女性喜爱","漫画日榜","漫画周榜","漫画月榜","原创周榜","新人周榜","R-18 日榜","R-18 男性喜爱","R-18 女性喜爱","R-18 周榜","R-18G 周榜","AI 日榜","AI R-18 日榜","AI 周榜","AI R-18 周榜"];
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
    <Button class="min-h-11" onPress={()=>props.list(props.card)}><Text class="font-semibold">{cardNames[props.card.kind]}</Text></Button>
    <If when={props.card.search||props.card.tag}><Text>{props.card.search||props.card.tag}</Text></If>
    <Each of={items()} key={i=>i.kind+":"+i.id}>{item=><Button class="min-h-11 flex-row items-center gap-2" onPress={()=>choose(item())}>
      <If when={item().cover}><View class="w-12 h-12"><DiscoveryCover url={item().cover!}/></View></If><Text class="flex-1">{item().title}</Text>
    </Button>}</Each>
    <If when={loading()}><Text>正在读取预览…</Text></If>
    <If when={error()}><Text>{error()}</Text></If>
    <If when={attempted()&&!error()&&!loading()&&!items().length}><Text>暂无可见条目</Text></If>
    <If when={props.uid&&!loading()&&(!attempted()||!!error())}><Button class="min-h-11" onPress={preview}><Text>{error()?"重试预览":"加载预览"}</Text></Button></If>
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
  return <View class="gap-2"><Button class="min-h-11" onPress={props.edit}><Text>编辑首页卡片</Text></Button>
    <If when={failure()}><Text>{failure()}</Text></If>
    <If when={data()&&!uid()}><Text>登录后可加载卡片预览</Text></If>
    <View class="flex-row flex-wrap gap-2" onLayout={({bounds}) => availableWidth.set(bounds.size.width)}>
      <Each of={data()?.layout.cards??[]}>{(card,index)=>
      <View testID={`home-preview-${index()}`} style={{width:cardWidth()}}>
        <CardPreview {...props} card={card()} uid={uid()} initial={index()<3}/>
      </View>}</Each></View>
  </View>;
}

function Parameters(props:{card:HomeCard;flags:number;set:(c:HomeCard)=>void}){
  const change=<K extends keyof HomeCard>(k:K,v:HomeCard[K])=>props.set({...props.card,[k]:v});
  const select=(flag:number,k:"work"|"simple"|"privacy"|"rank",name:string,choices:string[]) =>
    <If when={props.flags&flag}><MenuButton class="min-h-11" items={choices.map((label,i)=>({label,id:String(i),checked:i===props.card[k]}))}
      onSelect={({id})=>change(k,Number(id))}><Text>{name+" · "+choices[props.card[k]]}</Text></MenuButton></If>;
  const field=(flag:number,k:"user"|"series"|"entry"|"search"|"tag"|"date",label:string)=>
    <If when={props.flags&flag}><Input class="min-h-11" testID={"home-"+k} accessibilityLabel={label} placeholder={label}
      value={props.card[k]} onChange={({value})=>change(k,value)}/></If>;
  return <View class="gap-1">
    {select(1,"work","作品类型",["插画","漫画","小说"])}{select(2,"simple","作品类型",["插画与漫画","小说"])}
    {select(4,"privacy","可见性",["公开","私密"])}{select(8,"rank","榜单",rankLabels)}
    <If when={props.flags&16}><Button class="min-h-11" onPress={()=>change("specified",!props.card.specified)}><Text>{props.card.specified?"指定榜单日期":"最新可用日期"}</Text></Button>
      <If when={props.card.specified}>{field(16,"date","榜单日期 YYYY-MM-DD")}</If></If>
    {field(32,"user","用户 ID")}{field(64,"entry","作品 ID")}{field(128,"search","搜索词")}{field(256,"tag","收藏标签")}{field(512,"series","系列 ID")}
  </View>;
}

function DragHandle(props:{move:(steps:number)=>void}){
  const drag=PanResponder.create({onStartShouldSetPanResponder:()=>true,onPanResponderRelease:(_,g)=>props.move(Math.round(g.dy/52))});
  return <View {...drag.panHandlers} class="min-h-11 min-w-11 items-center justify-center" accessibilityLabel="拖动排序"><Text>↕</Text></View>;
}

export function EditHome(){
  const saved=signal<Saved|null>(null),cards=signal<HomeCard[]>([]),warnings=signal<string[]>([]),editing=signal(-1),notice=signal(""),busy=signal(false);
  let active=true;cleanup(()=>{active=false;});
  async function run(action:()=>Promise<void>){if(busy())return;busy.set(true);notice.set("");
    try{await action();}catch(e){if(active)notice.set(String(e));}finally{if(active)busy.set(false);}}
  function draft(layout:Saved["layout"]){cards.set(layout.cards);warnings.set(layout.warnings);editing.set(-1);}
  const load=()=>run(async()=>{const state=await HomeCards.list();if(active){saved.set(state);draft(state.layout);}});
  void load();
  function move(from:number,steps:number){const to=Math.max(0,Math.min(cards().length-1,from+steps));if(from===to)return;
    const next=[...cards()];next.splice(to,0,...next.splice(from,1));cards.set(next);editing.set(-1);}
  const modify=(index:number,card:HomeCard)=>cards.set(cards().map((old,i)=>i===index?card:old));
  return <NavPage title="编辑首页卡片"><Scroll class="flex-1" contentClass="gap-2 p-4">
    <If when={!saved()&&!busy()}><Button onPress={load}><Text>重新读取</Text></Button></If>
    <Each of={cards()}>{(card,index)=><View class="gap-1">
      <View class="flex-row gap-2 items-center"><DragHandle move={steps=>move(index(),steps)}/>
        <MenuButton class="min-h-11 flex-1" accessibilityLabel={`编排 · ${cardNames[card().kind]}`}
          items={[{id:"edit",label:"编辑参数"},...(index()>0?[{id:"up",label:"上移"}]:[]),...(index()+1<cards().length?[{id:"down",label:"下移"}]:[]),{id:"remove",label:"移除卡片"}]}
          onSelect={({id})=>{const i=index();if(id==="up"||id==="down")move(i,id==="up"?-1:1);else if(id==="remove"){cards.set(cards().filter((_,j)=>j!==i));editing.set(-1);}else editing.set(editing()===i?-1:i);}}>
          <Text>{cardNames[card().kind]}</Text></MenuButton></View>
    </View>}</Each>
    <If when={editing()>=0&&cards()[editing()]}><View class="gap-1"><Text>{`参数 · ${cardNames[cards()[editing()].kind]}`}</Text>
      <Parameters card={cards()[editing()]} flags={saved()?.sources.find(d=>d.kind===cards()[editing()].kind)?.flags??0} set={card=>modify(editing(),card)}/>
      <Button onPress={()=>editing.set(-1)}><Text>完成参数编辑</Text></Button></View></If>
    <Each of={warnings()}>{warning=><Text>{warning()}</Text>}</Each>
    <If when={saved()}><MenuButton class="min-h-11" accessibilityLabel="添加卡片" items={saved()!.sources.map(d=>({id:d.kind,label:cardNames[d.kind]}))}
      onSelect={({id})=>{const row=cards().reduce((max,c)=>Math.max(max,c.row+c.rows),0);cards.set([...cards(),newCard(id,row)]);editing.set(cards().length-1);}}><Text>添加卡片</Text></MenuButton>
      <Button class="min-h-11" disabled={busy()} onPress={()=>run(async()=>{const value=await HomeCards.importFile();if(active&&value)draft(value);})}><Text>导入首页 YAML</Text></Button>
      <ShareFile label="导出已保存的首页" title="home_page_cards.yaml" file={()=>HomeCards.exportFile()}/>
      <Button class="min-h-11" disabled={busy()} onPress={()=>run(async()=>{const value=await HomeCards.defaults();if(active)draft(value);})}><Text>还原默认卡片</Text></Button>
      <Button class="min-h-11" disabled={busy()} onPress={()=>run(async()=>{const s=saved()!;const value=await HomeCards.save(s.profile,s.revision,cards());
        if(active){saved.set(value);draft(value.layout);changes.set(changes()+1);notice.set("首页卡片已保存");}})}><Text>保存首页卡片</Text></Button>
    </If>
  </Scroll><If when={notice()}><Text class="p-2" testID="home-notice">{notice()}</Text></If></NavPage>;
}
