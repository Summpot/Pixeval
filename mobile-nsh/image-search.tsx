import { t } from "nsh/i18n";
import {cleanup, Clipboard, Image, platform, Scroll, signal, Text, View} from "nsh";
import {Button, Input, NavPage} from "nsh/base";
import {ImageSearch} from "pixeval/reader";
import type {LinkTarget} from "./pixiv-links";

type Match = Awaited<ReturnType<typeof ImageSearch.search>>[number];
type Post = Awaited<ReturnType<typeof ImageSearch.source>>;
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
  const key=signal(""), file=signal(""), busy=signal(false), error=signal(""), finished=signal(false);
  const credentials=signal<Awaited<ReturnType<typeof ImageSearch.keyStatus>> | null>(null);
  const matches=signal<Match[]>([]), source=signal<Post|null>(null), sourceSite=signal(""), showOriginal=signal(false), notice=signal("");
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
  function select(choose:()=>Promise<string|null|undefined>){
    return run(async current=>{
      const next=await choose();
      if(!current()) return;
      if(!next){error.set(t("imageSearch.SelectionCancelled"));return;}
      file.set(next); matches.set([]); finished.set(false);source.set(null);showOriginal.set(false);
    });
  }
  if(props.file) void select(()=>ImageSearch.artwork(props.file!));
  if(props.shared==="unsupported") error.set(t("imageSearch.UnreadableShare"));
  else if(props.shared) void select(async()=>{await ImageSearch.shared(props.shared!);return t("imageSearch.SharedImage");});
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
  return <NavPage title={t("shell.ImageSearch")}><Scroll class="flex-1" contentClass="gap-3 p-4" keyboardShouldPersistTaps="handled">
    <Input masked autoComplete="off" autoCorrect={false} autoCapitalize="none" testID="sauce-key" accessibilityLabel={t("imageSearch.Key")}
      placeholder={t("imageSearch.Key")} value={key()} onChange={({value})=>key.set(value)}/>
    <If when={credentials()?.supported}>
      <If when={credentials()?.saved}><Text>{t("imageSearch.KeySaved")}</Text></If>
      <Button class="min-h-11 justify-center" accessibilityLabel={t("imageSearch.SaveKey")} disabled={busy() || !key().trim()}
        onPress={()=>changeSavedKey(key().trim())}><Text>{t("imageSearch.SaveKey")}</Text></Button>
      <If when={credentials()?.saved}><Button class="min-h-11 justify-center" accessibilityLabel={t("imageSearch.RemoveKey")} disabled={busy()}
        onPress={()=>changeSavedKey(null)}><Text>{t("imageSearch.RemoveKey")}</Text></Button></If>
    </If>
    <Text>{t("imageSearch.Consent")}</Text>
    <View class="flex-row flex-wrap gap-2"><Button class="min-h-11" disabled={busy()} onPress={()=>select(()=>ImageSearch.pick())}><Text>{t("imageSearch.Pick")}</Text></Button>
      <Button class="min-h-11" disabled={busy()} onPress={()=>select(async()=>{
        if(platform.os==="android") {await ImageSearch.pasteAndroid();return t("imageSearch.ClipboardImage");}
        const image=await Clipboard.readImage();
        if(!image) throw new Error("imageSearch.UnreadableClip");
        await ImageSearch.pasted(image.url);return t("imageSearch.ClipboardImage");
      })}><Text>{t("imageSearch.Paste")}</Text></Button></View>
    <If when={file()}><Text>{file()}</Text></If>
    <Button class="min-h-11" disabled={busy()} onPress={search}><Text>{t("imageSearch.Submit")}</Text></Button>
    <If when={busy()}><Button class="min-h-11" onPress={cancel}><Text>{t("imageSearch.Cancel")}</Text></Button></If>
    <If when={error()}><Text>{error()}</Text></If>
    <If when={notice()}><Text>{notice()}</Text></If>
    <If when={finished() && !matches().length}><Text>{t("imageSearch.NoMatches")}</Text></If>
    <If when={source()}><View class="gap-2">
      <Text>{t("imageSearch.Source", {id:source()!.id,author:source()!.author})}</Text>
      <If when={source()!.restricted}><Text>{t("imageSearch.Restricted")}</Text></If>
      <Text>{source()!.tags.join("，")}</Text>
      <If when={source()!.original}><Button class="min-h-11" onPress={()=>showOriginal.set(!showOriginal())}><Text>{showOriginal()?t("imageSearch.HideOriginal"):t("imageSearch.ViewOriginal")}</Text></Button></If>
      <If when={source()!.original}><Button class="min-h-11" disabled={busy()} onPress={()=>run(async current=>{
        const added=await ImageSearch.download(sourceSite(),source()!.id);
        if(current()) notice.set(added?t("imageSearch.Queued"):t("imageSearch.AlreadyQueued"));
      })}><Text>{t("imageSearch.DownloadOriginal")}</Text></Button></If>
      <If when={showOriginal() && source()!.original}><Image src={source()!.original!} style={{width:"100%",height:320,objectFit:"contain"}}/></If>
    </View></If>
    <Each of={matches()}>{hit=><View class="gap-1"><Text>{`${hit().similarity} · ${hit().platform} · ${hit().title || hit().id || t("imageSearch.Untitled")}`}</Text>
      <If when={hit().author}><Text>{hit().author}</Text></If>
      <If when={hit().id}><Button class="min-h-11" disabled={busy()} onPress={()=>open(hit())}><Text>{t("imageSearch.OpenSource")}</Text></Button></If>
    </View>}</Each>
  </Scroll></NavPage>;
}
