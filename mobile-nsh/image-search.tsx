import { t, type TranslationKey } from "nsh/i18n";
import {cleanup, Clipboard, Image, platform, Scroll, signal, Text, View} from "nsh";
import {NavPage} from "nsh/base";
import {AppButton} from "./ui/button";
import {Badge, Chip} from "./ui/chip";
import {ErrorBanner, EmptyState, NoticeBar} from "./ui/controls";
import {TextField} from "./ui/input";
import {Card, SectionHeader} from "./ui/surface";
import {ImageSearch} from "pixeval/reader";
import type {LinkTarget} from "./pixiv-links";

type Match = Awaited<ReturnType<typeof ImageSearch.search>>[number];
type Selection = NonNullable<Awaited<ReturnType<typeof ImageSearch.pick>>>;
type Post = Awaited<ReturnType<typeof ImageSearch.source>>;
const tagKinds:Record<string,TranslationKey> = {
  artist:"imageSearchUi.Artists", character:"imageSearchUi.Characters", copyright:"imageSearchUi.Copyright",
  general:"imageSearchUi.General", meta:"imageSearchUi.Meta",
};
function categories(post:Post) {
  const grouped=new Map<string,string[]>();
  for(const tag of post.tags) {
    const names=grouped.get(tag.category);
    if(names) names.push(tag.name);
    else grouped.set(tag.category,[tag.name]);
  }
  return Array.from(grouped,([category,names])=>({category,names}));
}
function searchMessage(failure: unknown) {
  const message = failure instanceof Error ? failure.message : String(failure).replace(/^Error: /, "");
  switch (message) {
    case "imageSearch.InvalidKey":
    case "imageSearch.MissingKey":
    case "imageSearch.Network":
    case "imageSearch.BadResponse":
    case "imageSearch.Unavailable":
    case "imageSearch.UnreadableClip":
    case "imageSearch.Cancelled":
      return t(message);
  }
  const quota = /^imageSearch\.Quota:(\d+)$/.exec(message);
  if (quota) return t("imageSearch.Quota", {seconds: quota[1]});
  const status = /^imageSearch\.Service:(-?\d+)$/.exec(message);
  if (status) return t("imageSearch.Service", {status: status[1]});
  return message;
}
export function ReverseImageSearch(props:{file?:string; shared?:string; open:(target:LinkTarget)=>void}) {
  const key=signal(""), file=signal<Selection|null>(null), busy=signal(false), error=signal(""), finished=signal(false);
  const credentials=signal<Awaited<ReturnType<typeof ImageSearch.keyStatus>> | null>(null);
  const matches=signal<Match[]>([]), source=signal<Post|null>(null), sourceSite=signal(""), showOriginal=signal(false), notice=signal("");
  const configure=signal(false);
  let active=true, version=0;
  ImageSearch.cancel(true);
  cleanup(()=>{active=false; ++version; ImageSearch.cancel(true); key.set("");});
  ImageSearch.keyStatus().then(status => {
    if (active) credentials.set(status);
  }).catch(failure => { if (active) error.set(searchMessage(failure)); });

  async function changeSavedKey(value: string | null) {
    const state = credentials();
    if (!state?.supported) return;
    await run(async current => {
      await ImageSearch.setKey(state.profile, value);
      if (current()) {
        credentials.set({ ...state, saved: value !== null });
        key.set("");
      }
    });
  }
  async function run(action:(current:()=>boolean)=>Promise<void>){
    const request=++version;
    const current=()=>active && version===request;
    busy.set(true);error.set("");notice.set("");
    try {await action(current);} catch(e) {if(current()) error.set(searchMessage(e));}
    finally {if(current()) busy.set(false);}
  }
  function cancel(){
    ++version; ImageSearch.cancel(false); busy.set(false);error.set(t("imageSearch.Cancelled"));
  }
  function select(choose:()=>Promise<Selection|null|undefined>){
    ImageSearch.cancel(false);
    return run(async current=>{
      const next=await choose();
      if(!current()) return;
      if(!next){error.set(t("imageSearch.SelectionCancelled"));return;}
      file.set(next); matches.set([]); finished.set(false);source.set(null);showOriginal.set(false);
    });
  }
  if(props.file) void select(()=>ImageSearch.artwork(props.file!));
  if(props.shared==="unsupported") error.set(t("imageSearch.UnreadableShare"));
  else if(props.shared) void select(async()=>({...await ImageSearch.shared(props.shared!),name:t("imageSearch.SharedImage")}));
  function clear() {
    ++version; ImageSearch.cancel(true);
    file.set(null); matches.set([]); source.set(null); finished.set(false); showOriginal.set(false);
    busy.set(false); error.set(""); notice.set("");
  }
  async function paste() {
    if (platform.os === "android") return {...await ImageSearch.pasteAndroid(), name:t("imageSearch.ClipboardImage")};
    const image = await Clipboard.readImage();
    if (!image) throw new Error("imageSearch.UnreadableClip");
    return {...await ImageSearch.pasted(image.url), name:t("imageSearch.ClipboardImage")};
  }
  async function search(){
    if(!key().trim() && !credentials()?.saved){error.set(t("imageSearch.MissingKey"));return;}
    if(!file()){error.set(t("imageSearch.MissingFile"));return;}
    await run(async current=>{
      matches.set([]); source.set(null);finished.set(false);showOriginal.set(false);
      const results=await ImageSearch.search(key().trim());
      if(current()){matches.set(results);finished.set(true);}
    });
  }
  async function open(hit:Match){
    if(!hit.id) return;
    if(hit.platform==="pixiv"){props.open({kind:"artwork",id:hit.id});return;}
    await run(async current=>{
      source.set(null);showOriginal.set(false);
      const post=await ImageSearch.source(hit.platform,hit.id!);
      if(current()){source.set(post);sourceSite.set(hit.platform);}
    });
  }
  return <NavPage title={t("shell.ImageSearch")}><Scroll class="flex-1 bg-background" contentClass="gap-3 p-4" keyboardShouldPersistTaps="handled">
    <Card testID="image-select-card" style={{borderStyle:"dashed",borderWidth:2}}>
      <If when={file()} else={<SectionHeader title={t("imageSearchUi.Input")}/>}>
        <Image testID="image-selection-preview" accessibilityLabel={file()?.name}
          src={file()?.thumbnail ?? ""} class="w-full rounded-xl bg-muted" style={{height:136,objectFit:"contain"}}/>
        <Text class="font-semibold text-card-foreground">{file()?.name}</Text>
      </If>
      <View class="flex-row flex-wrap gap-2">
        <AppButton label={t("imageSearch.Pick")} icon="image" variant="tonal" disabled={busy()} onPress={()=>select(()=>ImageSearch.pick())}/>
        <AppButton label={t("imageSearch.Paste")} icon="copy" variant="outline" disabled={busy()} onPress={()=>select(paste)}/>
        <If when={file()}><AppButton label={t("imageSearchUi.Clear")} icon="close" variant="ghost" testID="image-selection-clear" onPress={clear}/></If>
      </View>
    </Card>
    <Text class="text-sm text-muted-foreground">{t("imageSearch.Consent")}</Text>
    <AppButton label={t("imageSearchUi.Start")} accessibilityLabel={t("imageSearch.Submit")} testID="image-search-submit"
      variant="primary" icon="search" loading={busy()} onPress={search}/>
    <If when={busy()}><AppButton label={t("imageSearch.Cancel")} icon="close" onPress={cancel}/></If>
    <If when={error()}><ErrorBanner message={error()}/></If>
    <If when={notice()}><NoticeBar message={notice()}/></If>
    <Card testID="image-key-card">
      <AppButton testID="image-key-toggle" label={t("imageSearchUi.KeySettings")} variant="ghost" icon="settings"
        accessibilityState={{expanded:configure()}} onPress={()=>configure.set(!configure())}/>
      <If when={credentials()?.saved}><Badge label={t("imageSearch.KeySaved")} tone="success"/></If>
      <If when={configure()}>
        <TextField masked autoComplete="off" autoCorrect={false} autoCapitalize="none" testID="sauce-key"
          label={t("imageSearch.Key")} value={key()} onChange={({value})=>key.set(value)}/>
        <If when={credentials()?.supported}>
          <AppButton label={t("imageSearch.SaveKey")} variant="outline" disabled={busy() || !key().trim()} onPress={()=>changeSavedKey(key().trim())}/>
          <If when={credentials()?.saved}><AppButton label={t("imageSearch.RemoveKey")} variant="ghost" disabled={busy()} onPress={()=>changeSavedKey(null)}/></If>
        </If>
      </If>
    </Card>
    <If when={finished() && !matches().length}><EmptyState icon="search" title={t("imageSearch.NoMatches")}/></If>
    <If when={source()}><Card testID="image-source-card">
      <SectionHeader title={t("imageSearch.Source", {id:source()!.id,author:source()!.author})}/>
      <Badge label={sourceSite()} tone="primary"/>
      <If when={source()!.restricted}><NoticeBar message={t("imageSearch.Restricted")}/></If>
      <Each of={categories(source()!)} key={group=>group.category}>{group=><View class="gap-1">
        <Text role="header" class="text-sm font-semibold text-muted-foreground">{tagKinds[group().category]?t(tagKinds[group().category]):group().category}</Text>
        <View class="flex-row flex-wrap gap-2"><Each of={group().names}>{name=><Chip label={name()}/>}</Each></View>
      </View>}</Each>
      <If when={source()!.original}><View class="flex-row flex-wrap gap-2">
        <AppButton icon="eye" label={showOriginal()?t("imageSearch.HideOriginal"):t("imageSearch.ViewOriginal")} onPress={()=>showOriginal.set(!showOriginal())}/>
        <AppButton icon="download" label={t("imageSearch.DownloadOriginal")} disabled={busy()} onPress={()=>run(async current=>{
          const added=await ImageSearch.download(sourceSite(),source()!.id);
          if(current()) notice.set(added?t("imageSearch.Queued"):t("imageSearch.AlreadyQueued"));
        })}/>
      </View></If>
      <If when={showOriginal() && source()!.original}><Image src={source()!.original!} style={{width:"100%",height:320,objectFit:"contain"}}/></If>
    </Card></If>
    <Each of={matches()}>{(hit,index)=><Card>
      <View class="flex-row flex-wrap items-center gap-2">
        <Badge testID={"image-similarity-"+index()} label={hit().similarity} tone={Number.parseFloat(hit().similarity)>=80?"success":"warning"}/>
        <Badge testID={"image-platform-"+index()} label={hit().platform} tone="primary"/>
      </View>
      <SectionHeader title={hit().title || hit().id || t("imageSearch.Untitled")} subtitle={hit().author}/>
      <If when={hit().id}><AppButton label={t("imageSearch.OpenSource")} icon="link" disabled={busy()} onPress={()=>open(hit())}/></If>
    </Card>}</Each>
  </Scroll></NavPage>;
}
