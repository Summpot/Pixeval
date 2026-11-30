import {appInfo,cleanup,openUrl,Scroll,signal,Text,View} from "nsh";
import {Button,NavPage} from "nsh/base";
import {Diagnostics} from "pixeval/reader";
import {catalog} from "./about-data";
import {ShareFile} from "./share-file";

export function About(){
  const info=appInfo(),section=signal(""),error=signal(""),busy=signal(false);
  const report=signal<Awaited<ReturnType<typeof Diagnostics.preview>>|null>(null);
  let active=true;cleanup(()=>{active=false;});
  async function link(url:string){
    try{const result=await openUrl(url);if(active && !result.opened)error.set("系统没有可用的浏览器");}
    catch(failure){if(active)error.set(String(failure));}
  }
  async function diagnostics(){
    if(busy())return;
    section.set("report");busy.set(true);error.set("");report.set(null);
    try{const text=await Diagnostics.preview();if(active)report.set(text);}
    catch(failure){if(active)error.set(String(failure));}finally{if(active)busy.set(false);}
  }
  return <NavPage title="关于 Pixeval"><Scroll class="flex-1" contentClass="p-4 gap-2">
    <Text>{info.version?"Pixeval "+info.version+(info.build?" · "+info.build:""):"Pixeval Native Shell"}</Text>
    <Text>{"原生核心 "+Diagnostics.nativeVersion()}</Text>
    <Button class="min-h-11" onPress={()=>section.set("release")}><Text>版本说明</Text></Button>
    <Button class="min-h-11" onPress={()=>section.set("support")}><Text>赞助者</Text></Button>
    <Button class="min-h-11" onPress={()=>section.set("libraries")}><Text>开源依赖</Text></Button>
    <Button class="min-h-11" onPress={()=>section.set("license")}><Text>GPL-3.0 许可证</Text></Button>
    <Button class="min-h-11" onPress={()=>link("https://github.com/Pixeval/Pixeval/issues/new/choose")}><Text>反馈问题</Text></Button>
    <Button class="min-h-11" disabled={busy()} onPress={diagnostics}><Text>查看诊断日志</Text></Button>
    <If when={section()==="release"}><View class="gap-2">
      <Text>此移动版本支持 EPUB 目录与段落续读、漫画原图另存，以及按资料编辑首页、导航和导入桌面设置。</Text>
      <Button class="min-h-11" onPress={()=>link("https://github.com/Pixeval/Pixeval/releases")}><Text>查看项目发布记录</Text></Button>
    </View></If>
    <If when={section()==="support"}><Each of={catalog.supporters} key={p=>p.login}>{p=>
      <Button class="min-h-11" onPress={()=>link("https://github.com/"+p().login)}><Text>{p().name+" · @"+p().login}</Text></Button>}</Each></If>
    <If when={section()==="libraries"}><Button class="min-h-11" onPress={()=>section.set("font-license")}><Text>Noto Sans SC · SIL Open Font License</Text></Button>
      <Text>移动端直接使用的开源库</Text><Each of={catalog.libraries} key={p=>p.name}>{p=>
      <Button class="min-h-11" onPress={()=>link(p().url)}><Text>{p().name+" "+p().version+" · "+p().license}</Text></Button>}</Each></If>
    <If when={section()==="license"}><Text>{Diagnostics.license()}</Text></If>
    <If when={section()==="font-license"}><Text>{Diagnostics.fontLicense()}</Text></If>
    <If when={section()==="report" && report()}><View class="gap-2">
      <Text>日志包含本次进程的状态事件、平台、缓存统计和下载计数。可先检查内容，再选择分享或保存。</Text>
      <ShareFile title="pixeval-diagnostics.json" label="导出诊断日志" file={()=>Diagnostics.exportFile(report()!.id)}/>
      <Text>{report()!.text}</Text>
    </View></If>
    <If when={error()}><Text>{error()}</Text></If>
  </Scroll></NavPage>;
}
