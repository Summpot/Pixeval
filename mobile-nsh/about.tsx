import { t } from "nsh/i18n";
import {appInfo,cleanup,openUrl,Scroll,signal,Text,View} from "nsh";
import {Button,NavPage} from "nsh/base";
import {Diagnostics} from "pixeval/reader";
import {catalog} from "./about-data";
import {ShareFile} from "./share-file";

export function About(){
  const info=appInfo(),section=signal(""),error=signal(""),busy=signal(false);
  const report=signal<Awaited<ReturnType<typeof Diagnostics.preview>>|null>(null);
  const notes = signal<string | null>(null);
  let active=true;cleanup(()=>{active=false;});
  async function link(url:string){
    try{const result=await openUrl(url);if(active && !result.opened)error.set(t("reader.NoBrowser"));}
    catch(failure){if(active)error.set(String(failure));}
  }
  async function diagnostics(){
    if(busy())return;
    section.set("report");busy.set(true);error.set("");report.set(null);
    try{const text=await Diagnostics.preview();if(active)report.set(text);}
    catch(failure){if(active)error.set(String(failure));}finally{if(active)busy.set(false);}
  }
  async function readRelease() {
    if (busy()) return;
    busy.set(true); error.set("");
    try {
      const text = await Diagnostics.latestRelease();
      if (active) notes.set(text ?? t("network.NoRelease"));
    } catch (failure) { if (active) error.set(String(failure)); }
    finally { if (active) busy.set(false); }
  }
  return <NavPage title={t("about.Title")}><Scroll class="flex-1" contentClass="p-4 gap-2">
    <Text>{info.version?"Pixeval "+info.version+(info.build?" · "+info.build:""):"Pixeval Native Shell"}</Text>
    <Text>{t("about.Core", {version: Diagnostics.nativeVersion()})}</Text>
    <Button class="min-h-11" onPress={()=>section.set("release")}><Text>{t("about.Release")}</Text></Button>
    <Button class="min-h-11" onPress={()=>section.set("support")}><Text>{t("about.Sponsors")}</Text></Button>
    <Button class="min-h-11" onPress={()=>section.set("libraries")}><Text>{t("about.Libraries")}</Text></Button>
    <Button class="min-h-11" onPress={()=>section.set("license")}><Text>{t("about.License")}</Text></Button>
    <Button class="min-h-11" onPress={()=>link("https://github.com/Pixeval/Pixeval/issues/new/choose")}><Text>{t("about.Issue")}</Text></Button>
    <Button class="min-h-11" disabled={busy()} onPress={diagnostics}><Text>{t("about.ViewLog")}</Text></Button>
    <If when={section()==="release"}><View class="gap-2">
      <Text>{t("about.Changes")}</Text>
      <Button class="min-h-11" disabled={busy()} onPress={readRelease}><Text>{t("network.OnlineNotes")}</Text></Button>
      <If when={notes()}><Text>{notes()}</Text></If>
      <Button class="min-h-11" onPress={()=>link("https://github.com/Pixeval/Pixeval/releases")}><Text>{t("about.Releases")}</Text></Button>
    </View></If>
    <If when={section()==="support"}><Each of={catalog.supporters} key={p=>p.login}>{p=>
      <Button class="min-h-11" onPress={()=>link("https://github.com/"+p().login)}><Text>{p().name+" · @"+p().login}</Text></Button>}</Each></If>
    <If when={section()==="libraries"}><Button class="min-h-11" onPress={()=>section.set("font-license")}><Text>Noto Sans SC · SIL Open Font License</Text></Button>
      <Text>{t("about.Direct")}</Text><Each of={catalog.libraries} key={p=>p.name}>{p=>
      <Button class="min-h-11" onPress={()=>link(p().url)}><Text>{p().name+" "+p().version+" · "+p().license}</Text></Button>}</Each></If>
    <If when={section()==="license"}><Text>{Diagnostics.license()}</Text></If>
    <If when={section()==="font-license"}><Text>{Diagnostics.fontLicense()}</Text></If>
    <If when={section()==="report" && report()}><View class="gap-2">
      <Text>{t("about.ReportInfo")}</Text>
      <ShareFile title="pixeval-diagnostics.json" label={t("about.ExportLog")} file={()=>Diagnostics.exportFile(report()!.id)}/>
      <Text>{report()!.text}</Text>
    </View></If>
    <If when={error()}><Text>{error()}</Text></If>
  </Scroll></NavPage>;
}
