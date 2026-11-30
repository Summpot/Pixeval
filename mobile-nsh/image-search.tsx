import {cleanup, Clipboard, Image, platform, Scroll, signal, Text, View} from "nsh";
import {Button, Input, NavPage} from "nsh/base";
import {ImageSearch} from "pixeval/reader";
import type {LinkTarget} from "./pixiv-links";

type Match = Awaited<ReturnType<typeof ImageSearch.search>>[number];
type Post = Awaited<ReturnType<typeof ImageSearch.source>>;
export function ReverseImageSearch(props:{file?:string; shared?:string; open:(target:LinkTarget)=>void}) {
  const key=signal(""), file=signal(""), busy=signal(false), error=signal(""), finished=signal(false);
  const matches=signal<Match[]>([]), source=signal<Post|null>(null), sourceSite=signal(""), showOriginal=signal(false), notice=signal("");
  let active=true, version=0;
  ImageSearch.cancel(true);
  cleanup(()=>{active=false; ++version; ImageSearch.cancel(true); key.set("");});
  async function run(action:(current:()=>boolean)=>Promise<void>){
    const request=++version;
    const current=()=>active && version===request;
    busy.set(true);error.set("");notice.set("");
    try {await action(current);} catch(e) {if(current()) error.set(String(e));}
    finally {if(current()) busy.set(false);}
  }
  function cancel(){
    ++version; ImageSearch.cancel(false); busy.set(false);error.set("操作已取消");
  }
  function select(choose:()=>Promise<string|null|undefined>){
    return run(async current=>{
      const next=await choose();
      if(!current()) return;
      if(!next){error.set("已取消选择");return;}
      file.set(next); matches.set([]); finished.set(false);source.set(null);showOriginal.set(false);
    });
  }
  if(props.file) void select(()=>ImageSearch.artwork(props.file!));
  if(props.shared==="unsupported") error.set("无法读取这次图片分享，请重新选择图片");
  else if(props.shared) void select(()=>ImageSearch.shared(props.shared!));
  async function search(){
    if(!key().trim()){error.set("请填写 SauceNAO API 密钥");return;}
    if(!file()){error.set("请先选择图片");return;}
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
  return <NavPage title="以图搜图"><Scroll class="flex-1" contentClass="gap-3 p-4">
    <Input masked autoComplete="off" autoCorrect={false} autoCapitalize="none" testID="sauce-key" accessibilityLabel="SauceNAO API 密钥"
      placeholder="SauceNAO API 密钥" value={key()} onChange={({value})=>key.set(value)}/>
    <Text>密钥仅在本页使用。开始检索时，所选图片将发送到 SauceNAO。</Text>
    <View class="flex-row gap-2"><Button class="min-h-11" disabled={busy()} onPress={()=>select(()=>ImageSearch.pick())}><Text>选择图片</Text></Button>
      <Button class="min-h-11" disabled={busy()} onPress={()=>select(async()=>{
        if(platform.os==="android") return ImageSearch.pasteAndroid();
        const image=await Clipboard.readImage();
        if(!image) throw new Error("剪贴板没有图片");
        return ImageSearch.pasted(image.url);
      })}><Text>粘贴图片</Text></Button></View>
    <If when={file()}><Text>{file()}</Text></If>
    <Button class="min-h-11" disabled={busy()} onPress={search}><Text>发送图片并检索</Text></Button>
    <If when={busy()}><Button class="min-h-11" onPress={cancel}><Text>取消操作</Text></Button></If>
    <If when={error()}><Text>{error()}</Text></If>
    <If when={notice()}><Text>{notice()}</Text></If>
    <If when={finished() && !matches().length}><Text>没有找到匹配作品</Text></If>
    <If when={source()}><View class="gap-2">
      <Text>{`来源作品 ${source()!.id} · ${source()!.author}`}</Text>
      <If when={source()!.restricted}><Text>来源作品已移除或受限</Text></If>
      <Text>{source()!.tags.join("，")}</Text>
      <If when={source()!.original}><Button class="min-h-11" onPress={()=>showOriginal.set(!showOriginal())}><Text>{showOriginal()?"收起原图":"查看原图"}</Text></Button></If>
      <If when={source()!.original}><Button class="min-h-11" disabled={busy()} onPress={()=>run(async current=>{
        const added=await ImageSearch.download(sourceSite(),source()!.id);
        if(current()) notice.set(added?"已加入普通下载":"原图已在下载队列中");
      })}><Text>下载来源原图</Text></Button></If>
      <If when={showOriginal() && source()!.original}><Image src={source()!.original!} style={{width:"100%",height:320,objectFit:"contain"}}/></If>
    </View></If>
    <Each of={matches()}>{hit=><View class="gap-1"><Text>{`${hit().similarity} · ${hit().platform} · ${hit().title || hit().id || "未命名作品"}`}</Text>
      <If when={hit().author}><Text>{hit().author}</Text></If>
      <If when={hit().id}><Button class="min-h-11" disabled={busy()} onPress={()=>open(hit())}><Text>打开来源作品</Text></Button></If>
    </View>}</Each>
  </Scroll></NavPage>;
}
