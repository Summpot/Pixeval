import { t } from "nsh/i18n";
import {appInfo,cleanup,openUrl,Scroll,signal,Text,token,View,windowSize} from "nsh";
import {NavPage} from "nsh/base";
import {Diagnostics} from "pixeval/reader";
import {catalog} from "./about-data";
import {ShareFile} from "./share-file";
import { AppButton } from "./ui/button";
import { ErrorBanner, SegmentedControl } from "./ui/controls";
import { Icon } from "./ui/icon";
import { Card, GroupedList, ListRow, SectionHeader } from "./ui/surface";

const sections = {release:"about.Release", support:"about.Sponsors", libraries:"about.Libraries", license:"about.License", report:"about.ViewLog"} as const;
type Section = keyof typeof sections;

export function About(){
  const info=appInfo(),section=signal<Section>("release"),error=signal(""),busy=signal(false);
  const fontLicense=signal(false);
  const report=signal<Awaited<ReturnType<typeof Diagnostics.preview>>|null>(null);
  const notes = signal<string | null>(null);
  let active=true;cleanup(()=>{active=false;});
  async function link(url:string){
    try{const result=await openUrl(url);if(active && !result.opened)error.set(t("reader.NoBrowser"));}
    catch(failure){if(active)error.set(String(failure));}
  }
  async function diagnostics(){
    if(busy())return;
    busy.set(true);error.set("");report.set(null);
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
  const options = () => (Object.keys(sections) as Section[]).map(value => ({value, label:t(sections[value]), testID:"about-tab-" + value, disabled:busy()}));
  const groups = () => windowSize().width >= 700 ? [options()] : [options().slice(0,3), options().slice(3)];
  function choose(value: Section) {
    section.set(value); fontLicense.set(false); error.set("");
    if (value === "report") void diagnostics();
  }
  return <NavPage title={t("about.Title")}><Scroll testID="about-page" class="flex-1 bg-background" contentClass="p-3 gap-3">
    <Card><View class="flex-row items-center gap-3"><Icon name="info" size={32} color={token("primary")} /><View class="flex-1 gap-1">
      <Text role="header" class="text-xl font-semibold text-card-foreground">{info.version?"Pixeval "+info.version+(info.build?" · "+info.build:""):"Pixeval Native Shell"}</Text>
      <Text class="text-sm text-muted-foreground">{t("about.Core", {version: Diagnostics.nativeVersion()})}</Text>
    </View></View>
    <Each of={groups()}>{group => <SegmentedControl value={section()} options={group()} accessibilityLabel={t("accountUi.AboutSections")} onChange={choose} />}</Each></Card>
    <If when={section()==="release"}><Card>
      <Text class="text-card-foreground">{t("about.Changes")}</Text>
      <AppButton icon="refresh" label={t("network.OnlineNotes")} loading={busy()} onPress={readRelease} />
      <If when={notes()}><Text class="text-card-foreground">{notes()}</Text></If>
    </Card><GroupedList><ListRow icon="link" title={t("about.Releases")} onPress={()=>link("https://github.com/Pixeval/Pixeval/releases")} />
      <ListRow icon="message" title={t("about.Issue")} onPress={()=>link("https://github.com/Pixeval/Pixeval/issues/new/choose")} divider={false} /></GroupedList></If>
    <If when={section()==="support"}><GroupedList><Each of={catalog.supporters} key={p=>p.login}>{p=>
      <ListRow icon="user" title={p().name} subtitle={"@"+p().login} onPress={()=>link("https://github.com/"+p().login)} />}</Each></GroupedList></If>
    <If when={section()==="libraries"}>
      <GroupedList><ListRow title="Noto Sans SC · SIL Open Font License" icon="book" onPress={()=>fontLicense.set(!fontLicense())} divider={false}/></GroupedList>
      <If when={fontLicense()}><Card><Text class="text-card-foreground">{Diagnostics.fontLicense()}</Text></Card></If>
      <SectionHeader title={t("about.Direct")} /><GroupedList><Each of={catalog.libraries} key={p=>p.name}>{p=>
        <ListRow title={p().name+" "+p().version} subtitle={p().license} onPress={()=>link(p().url)} />}</Each></GroupedList></If>
    <If when={section()==="license"}><Card><Text class="text-card-foreground">{Diagnostics.license()}</Text></Card></If>
    <If when={section()==="report" && report()}><Card>
      <Text class="text-card-foreground">{t("about.ReportInfo")}</Text>
      <ShareFile title="pixeval-diagnostics.json" label={t("about.ExportLog")} file={()=>Diagnostics.exportFile(report()!.id)}/>
      <Text class="font-mono text-sm text-muted-foreground">{report()!.text}</Text>
    </Card></If>
    <If when={error()}><ErrorBanner message={error()} action={section()==="report" ? <AppButton icon="refresh" label={t("shell.Retry")} onPress={diagnostics}/> : undefined} /></If>
  </Scroll></NavPage>;
}
