import { Haptics } from "nsh/mobile";
import { t } from "nsh/i18n";
import {cleanup,effect,Scroll,signal,Text,View,windowSize} from "nsh";
import {NavPage} from "nsh/base";
import { AppButton } from "./ui/button";
import { Card, Divider, GroupedList, SectionHeader } from "./ui/surface";
import { EmptyState, ErrorBanner, NoticeBar, Skeleton } from "./ui/controls";
import { TextField } from "./ui/input";
import { Icon } from "./ui/icon";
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

function filterSummary(card: HomeCard, flags: number) {
  const parts = [card.search, card.tag && "#" + card.tag];
  if (flags & 1) parts.push([t("subscriptions.Art"), t("subscriptions.Manga"), t("subscriptions.Novels")][card.work]);
  if (flags & 2) parts.push(card.simple ? t("subscriptions.Novels") : t("home.ArtManga"));
  if (flags & 4) parts.push(card.privacy ? t("home.Private") : t("home.Public"));
  if (flags & 8 && rankKeys[card.rank]) parts.push(t(rankKeys[card.rank]));
  if (flags & 16 && card.specified) parts.push(card.date);
  parts.push(card.user, card.series, card.entry);
  return parts.filter(Boolean).join(" · ");
}

function PreviewTile(props: { item: Item; choose: (item: Item) => void }) {
  return <AppButton variant="ghost" accessibilityLabel={props.item.title} onPress={() => props.choose(props.item)}
    class="w-32 flex-col items-start justify-start gap-1 p-0 rounded-xl overflow-hidden">
    <View class="w-full h-28 bg-muted items-center justify-center rounded-xl overflow-hidden">
      <If when={props.item.cover} else={<Icon name="image" size={28}/>}>
        <DiscoveryCover url={props.item.cover!}/>
      </If>
    </View>
    <Text class="text-sm font-medium text-card-foreground" style={{numberOfLines: 2}}>{props.item.title}</Text>
    <If when={props.item.author}><Text class="text-xs text-muted-foreground" style={{numberOfLines: 1}}>{props.item.author}</Text></If>
  </AppButton>;
}

function CardPreview(props: Open & { card: HomeCard; uid: string; flags: number; index: number }) {
  const items = signal<Item[]>([]), loading = signal(false), attempted = signal(false), error = signal("");
  let live = true, handle: number | undefined;
  function release() {
    if (handle !== undefined) Discovery.close(handle);
    handle = undefined;
  }
  cleanup(() => { live = false; release(); });

  async function preview() {
    if (!props.uid || loading()) return;
    loading.set(true);
    error.set("");
    try {
      const feed = await HomeCards.open(props.uid, props.card);
      if (!live) { Discovery.close(feed); return; }
      handle = feed;
      const page = await Discovery.next(props.uid, feed);
      if (!live) return;
      const hidden = new Set((await Discovery.filterWorks(feed)).hidden);
      if (live) items.set(page.items.filter(item => !hidden.has(item.kind + ":" + item.id)).slice(0, 6));
    } catch (e) {
      if (live) error.set(String(e));
    } finally {
      release();
      if (live) { loading.set(false); attempted.set(true); }
    }
  }
  if (props.index < 3 && props.uid) void preview();

  function choose(item: Item) {
    if (item.kind === "spotlight") {
      if (item.article) props.article(item.title, item.article);
    } else props.open({kind: item.kind, id: item.id});
  }
  return <Card testID={`home-section-${props.index}`}>
    <View class="flex-row flex-wrap items-center gap-1">
      <View class="flex-1"><SectionHeader title={cardName(props.card.kind)} subtitle={filterSummary(props.card, props.flags)}/></View>
      <AppButton variant="ghost" size="sm" testID={`home-all-${props.index}`} accessibilityLabel={t("homeUi.ViewAllIn", {name: cardName(props.card.kind)})}
        label={t("homeUi.ViewAll")} onPress={() => props.list(props.card)} />
    </View>
    <If when={items().length}>
      <Scroll horizontal testID={`home-rail-${props.index}`} contentClass="flex-row gap-3">
        <Each of={items()} key={item => item.kind + ":" + item.id}>{item => <PreviewTile item={item()} choose={choose}/>}</Each>
      </Scroll>
    </If>
    <If when={loading()}>
      <View accessibilityLabel={t("home.Reading")} class="flex-row gap-3 overflow-hidden">
        <Skeleton width={128} height={112}/><Skeleton width={128} height={112}/>
      </View>
    </If>
    <If when={error()}><ErrorBanner message={error()} action={<AppButton size="sm" label={t("home.Retry")} onPress={preview}/>}/></If>
    <If when={attempted() && !error() && !loading() && !items().length}><EmptyState title={t("home.Empty")} icon="grid"/></If>
    <If when={props.uid && !loading() && !attempted()}>
      <AppButton variant="outline" size="sm" label={t("home.Load")} onPress={preview}/>
    </If>
  </Card>;
}

export function HomeFeed(props: Open & { edit?: () => void; profile: string }) {
  const data = signal<Saved | null>(null), uid = signal(""), failure = signal("");
  const availableWidth = signal(0);
  function cardWidth(): number | "100%" {
    const {width, height} = windowSize();
    if (Math.min(width, height) < 600) return "100%";
    const available = availableWidth(), gap = 12;
    const columns = Math.max(1, Math.floor((available + gap) / (320 + gap)));
    return columns === 1 ? "100%" : Math.floor((available - (columns - 1) * gap) / columns);
  }
  let version = 0;
  cleanup(() => { ++version; });
  effect(() => {
    changes(); props.profile;
    const run = ++version;
    data.set(null); failure.set("");
    void Promise.all([HomeCards.list(), MobileAccounts.list()]).then(([value, accounts]) => {
      if (run === version) { uid.set(accounts.activeUid ?? ""); data.set(value); }
    }).catch(e => { if (run === version) failure.set(String(e)); });
  });
  return <View class="gap-3">
    <If when={failure()}><ErrorBanner message={failure()}/></If>
    <If when={!data() && !failure()}><Skeleton height={100}/></If>
    <If when={data() && !uid()}><Text class="text-muted-foreground">{t("home.SignIn")}</Text></If>
    <View class="flex-row flex-wrap gap-3" onLayout={({bounds}) => availableWidth.set(bounds.size.width)}>
      <Each of={data()?.layout.cards ?? []}>{(card,index) =>
        <View testID={`home-preview-${index()}`} style={{width: cardWidth()}}>
          <CardPreview {...props} card={card()} uid={uid()} index={index()} flags={data()?.sources.find(s => s.kind === card().kind)?.flags ?? 0}/>
        </View>
      }</Each>
    </View>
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
    <If when={props.flags&flag}><TextField class="min-h-11" testID={"home-"+k} accessibilityLabel={label} placeholder={label}
      value={props.card[k]} onChange={({value})=>change(k,value)}/></If>;
  return <View class="gap-1">
    {select(1,"work",t("home.WorkType"),[t("subscriptions.Art"),t("subscriptions.Manga"),t("subscriptions.Novels")])}{select(2,"simple",t("home.WorkType"),[t("home.ArtManga"),t("subscriptions.Novels")])}
    {select(4,"privacy",t("home.Visibility"),[t("home.Public"),t("home.Private")])}{select(8,"rank",t("home.Ranking"),rankKeys.map(key => t(key)))}
    <If when={props.flags&16}><AppButton class="min-h-11" onPress={()=>change("specified",!props.card.specified)}><Text>{props.card.specified?t("home.FixedDate"):t("home.LatestDate")}</Text></AppButton>
      <If when={props.card.specified}>{field(16,"date",t("home.RankDate"))}</If></If>
    {field(32,"user",t("home.UserId"))}{field(64,"entry",t("home.WorkId"))}{field(128,"search",t("home.Query"))}{field(256,"tag",t("home.BookmarkTag"))}{field(512,"series",t("home.SeriesId"))}
  </View>;
}

export function EditHome(props: { preview?: () => void }){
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
    Haptics.selection();
    const next=[...cards()];next.splice(to,0,...next.splice(from,1));cards.set(next);editing.set(-1);openMenu.set(null);}
  const modify=(index:number,card:HomeCard)=>cards.set(cards().map((old,i)=>i===index?card:old));
  return <NavPage title={t("shell.EditCards")} popOnBack={openMenu() === null}
    popOnSwipe={openMenu() === null} onBackPress={() => openMenu.set(null)}><Scroll class="flex-1 bg-background" contentClass="gap-3 p-4" keyboardShouldPersistTaps="handled">
    <If when={props.preview && saved()}><AppButton testID="home-layout-preview" variant="outline" icon="eye" label={t("homeUi.PreviewSaved")} onPress={props.preview}/></If>
    <If when={!saved()&&!busy()}><AppButton onPress={load}><Text>{t("home.Reload")}</Text></AppButton></If>
    <If when={saved()}><SectionHeader title={t("editor.HomeOrder")}/></If>
    <If when={cards().length}><GroupedList><Each of={cards()}>{(card, index) => <View>
      <EditorActions title={cardName(card().kind)} name={t("navigation.EditItem", {name: cardName(card().kind)})}
        subtitle={filterSummary(card(), saved()?.sources.find(source => source.kind === card().kind)?.flags ?? 0)}
        dragID={`home-reorder-${index()}`} move={steps => move(index(), steps)}
        open={openMenu() === index()} toggle={() => toggle(index())}
        items={[{id:"edit", label:t("home.EditParams")}, ...(index() > 0 ? [{id:"up", label:t("navigation.Up")}] : []),
          ...(index() + 1 < cards().length ? [{id:"down", label:t("navigation.Down")}] : []), {id:"remove", label:t("home.Remove")}]}
        choose={id => {
          openMenu.set(null);
          const i = index();
          if (id === "up" || id === "down") move(i, id === "up" ? -1 : 1);
          else if (id === "remove") { cards.set(cards().filter((_, j) => j !== i)); editing.set(-1); }
          else editing.set(editing() === i ? -1 : i);
        }}/>
      <If when={index() + 1 < cards().length}><Divider/></If>
    </View>}</Each></GroupedList></If>
    <If when={editing()>=0&&cards()[editing()]}><Card><SectionHeader title={t("home.Parameters", {name: cardName(cards()[editing()].kind)})}/>
      <Parameters card={cards()[editing()]} flags={saved()?.sources.find(d=>d.kind===cards()[editing()].kind)?.flags??0}
        menu={openMenu()} toggle={toggle} close={()=>openMenu.set(null)} set={card=>modify(editing(),card)}/>
      <AppButton variant="tonal" icon="check" label={t("home.Finish")} onPress={()=>editing.set(-1)}/></Card></If>
    <Each of={warnings()}>{warning=><NoticeBar message={warning()}/>}</Each>
    <If when={saved()}><GroupedList><EditorActions name={t("home.Add")} title={t("home.Add")} open={openMenu()==="add"} toggle={()=>toggle("add")}
      items={saved()!.sources.map(d=>({id:d.kind,label:cardName(d.kind)}))}
      choose={id=>{openMenu.set(null);const row=cards().reduce((max,c)=>Math.max(max,c.row+c.rows),0);cards.set([...cards(),newCard(id,row)]);editing.set(cards().length-1);}}/>
      </GroupedList>
      <Card><SectionHeader title={t("editor.LayoutFiles")}/>
        <AppButton variant="outline" icon="download" label={t("home.Import")} disabled={busy()}
          onPress={() => run(async () => { const value = await HomeCards.importFile(); if (active && value) draft(value); })}/>
        <ShareFile label={t("home.Export")} title="home_page_cards.yaml" file={() => HomeCards.exportFile()}/>
        <AppButton variant="tonal" icon="refresh" label={t("home.Restore")} disabled={busy()}
          onPress={() => run(async () => { const value = await HomeCards.defaults(); if (active) draft(value); })}/>
      </Card>
      <AppButton variant="primary" icon="check" label={t("home.Save")} disabled={busy()} onPress={() => run(async () => {
        const current = saved()!;
        const value = await HomeCards.save(current.profile, current.revision, cards());
        if (active) { saved.set(value); draft(value.layout); changes.set(changes()+1); notice.set(t("home.Saved")); }
      })}/>
    </If>
  </Scroll><If when={notice()}><NoticeBar testID="home-notice" message={notice()}/></If></NavPage>;
}
