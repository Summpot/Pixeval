import { Haptics } from "nsh/mobile";
import { cleanup, computed, effect, Image, safeArea, Scroll, signal, Text, token, View } from "nsh";
import { NavPage, Tab, Tabs } from "nsh/base";
import { MobileNavigation } from "pixeval/reader";
import { t } from "nsh/i18n";
import { EditorActions } from "./editor-actions";
import { ShareFile } from "./share-file";
import { refreshLanguage } from "./ui-language";
import { AppButton } from "./ui/button";
import { ErrorBanner, NoticeBar } from "./ui/controls";
import { Icon, icons, type IconName } from "./ui/icon";
import { Card, Divider, GroupedList, ListRow, SectionHeader, TabPresentation } from "./ui/surface";

type Saved = Awaited<ReturnType<typeof MobileNavigation.list>>;
type Menu = Saved["menu"];
type Entry = Menu["bar"][number];
type Zone = "bar" | "more";

const pageIcons = {
  Home: "home", Search: "search", WorkRecommended: "compass", WorkRanking: "arrow-up",
  WorkBookmarks: "bookmark", WorkFollowing: "heart", WorkMyPixiv: "users", WorkNew: "image",
  Series: "layers", UserRecommended: "user", Spotlight: "eye", UserFollowing: "users",
  UserFollower: "user", UserMyPixiv: "users", BrowsingHistory: "history", WatchLater: "clock",
  Download: "download", Settings: "settings", More: "more",
} as const satisfies Record<string, IconName>;

function pageLabel(page: string) {
  if (page === "OpenLink") return t("shell.OpenLink");
  if (page === "ImageSearch") return t("shell.ImageSearch");
  return page in pageIcons ? t(`navigation.${page as keyof typeof pageIcons}`) : page;
}

function pageIcon(page: string): IconName {
  if (page === "OpenLink") return "link";
  if (page === "ImageSearch") return "image";
  return pageIcons[page as keyof typeof pageIcons] ?? "grid";
}

const label = (entry: Entry) => entry.title && !entry.title.startsWith("$") ? entry.title : pageLabel(entry.page);
const changed = signal(0);

export function NavigationBar(props: {
  profile: string; active: string; go: (page: string) => void; rail?: boolean;
  onEntriesChange?: (pages: string[]) => void;
}) {
  const entries = signal<Entry[]>([]);
  const tabs = computed(() => [...entries(), {page: "More", title: ""}]);
  let generation = 0;
  effect(() => {
    props.profile;
    changed();
    const request = ++generation;
    entries.set([]);
    void refreshLanguage();
    void MobileNavigation.list().then(value => {
      if (generation !== request) return;
      entries.set(value.menu.bar);
      props.onEntriesChange?.(value.menu.bar.map(entry => entry.page));
    }).catch(() => { /* The More page can reopen the editor and retry the saved layout. */ });
  });
  cleanup(() => { ++generation; });
  // NSH chooses keyboard arrow navigation when Tabs mounts. Rebuild the list on rotation.
  const orientation = (): "horizontal" | "vertical" => props.rail ? "vertical" : "horizontal";
  return <Each of={[orientation()]} key={axis => axis}>{axis =>
    <Tabs testID={axis() === "vertical" ? "navigation-rail" : "navigation-bar"}
    orientation={axis()}
    class={axis() === "vertical" ? "w-24 shrink-0 gap-2 border-r border-border bg-card py-3"
      : "shrink-0 flex-row border-t border-border bg-card pt-1"}
    style={{ paddingLeft: 8 + safeArea().left, paddingRight: 8 + (props.rail ? 0 : safeArea().right),
      paddingBottom: (props.rail ? 8 : 4) + safeArea().bottom }}>
    <Each of={tabs()} key={entry => entry.page}>{entry =>
      <Tab testID={`nav-tab-${entry().page}`} selected={props.active === entry().page}
        class={`min-h-11 min-w-11 items-center justify-center gap-1 rounded-xl py-1 active:opacity-75 ${props.rail ? "w-full" : "flex-1"}`}
        accessibilityLabel={entry().page === "More" ? t("navigation.More") : t("navigation.Action", {name: label(entry())})}
        onPress={() => props.go(entry().page)}>
        <If when={props.active === entry().page} else={
          <Image src={icons[pageIcon(entry().page)]} accessibilityElementsHidden
            style={{width: 24, height: 24, marginTop: 2, marginBottom: 2, flexShrink: 0,
              tintColor: token("muted-foreground"), pointerEvents: "none"}} />
        }>
          <View class="h-7 w-11 items-center justify-center rounded-full bg-primary/15">
            <Icon name={pageIcon(entry().page)} size={24} color={token("primary")} />
          </View>
        </If>
        <Text class={`w-full truncate text-center text-xs ${props.active === entry().page ? "font-semibold text-primary" : "font-medium text-muted-foreground"}`}>
          {label(entry())}
        </Text>
      </Tab>
    }</Each>
  </Tabs>}</Each>;
}

const quickRows = [
  ["OpenLink", "ImageSearch"],
  ["WatchLater", "BrowsingHistory"],
];
const fixedGroup = ["UserRecommended", "Spotlight", "Series", "Settings"];
function More(props: {
  menu: Menu | null; profileLabel?: string; go: (page: string) => void; customize: () => void;
}) {
  const group = computed(() => {
    const configured = props.menu?.more ?? [];
    const seen = new Set(quickRows.flat());
    const entries: Entry[] = [];
    const fallback = props.menu?.bar.some(entry => entry.page === "Home") ? fixedGroup : ["Home", ...fixedGroup];
    for (const entry of [...configured, ...fallback.map(page => ({page, title: ""}))]) {
      if (!seen.has(entry.page)) { entries.push(entry); seen.add(entry.page); }
    }
    return entries;
  });
  const quickLabel = (page: string) => label(props.menu?.more.find(item => item.page === page) ?? {page, title: ""});
  return <View testID="more-content" class="gap-4">
    <Card>
      <ListRow testID="more-accounts" icon="user" title={props.profileLabel || t("shell.Guest")}
        subtitle={t("navigation.ManageAccounts")}
        accessibilityLabel={t("shell.Account", {name: props.profileLabel || t("shell.Guest")})}
        onPress={() => props.go("Accounts")} divider={false} />
    </Card>
    <View class="gap-2">
      <SectionHeader title={t("navigation.Shortcuts")} />
      <Each of={quickRows}>{row => <View class="flex-row gap-2">
        <Each of={row()} key={page => page}>{page =>
          <AppButton variant="tonal" class="flex-1" testID={`more-${page()}`}
            icon={pageIcon(page())} label={quickLabel(page())}
            accessibilityLabel={page() === "OpenLink" || page() === "ImageSearch" ? quickLabel(page())
              : t("navigation.Action", {name: quickLabel(page())})} onPress={() => props.go(page())} />
        }</Each>
      </View>}</Each>
    </View>
    <GroupedList>
      <Each of={group()} key={entry => entry.page}>{entry =>
        <ListRow testID={`more-${entry().page}`} icon={pageIcon(entry().page)} title={label(entry())}
          accessibilityLabel={t("navigation.Action", {name: label(entry())})} onPress={() => props.go(entry().page)} />
      }</Each>
      <ListRow title={t("navigation.Edit")} icon="edit" onPress={props.customize} divider={false}/>
    </GroupedList>
  </View>;
}

export function NavigationMenu(props: {
  edit: boolean; profile?: string; profileLabel?: string; visible?: boolean; go: (page: string) => void; customize: () => void;
}) {
  const saved = signal<Saved | null>(null), draft = signal<Menu | null>(null);
  const busy = signal(false), message = signal(""), failed = signal(false), openMenu = signal("");
  let active = true, request = 0;
  cleanup(() => { active = false; ++request; });
  function toggle(id: string) { openMenu.set(openMenu() === id ? "" : id); }
  async function run(action: () => Promise<void>) {
    if (busy()) return;
    busy.set(true); message.set(""); failed.set(false);
    try { await action(); }
    catch (e) { if (active) { failed.set(true); message.set(String(e)); } }
    finally { if (active) busy.set(false); }
  }
  async function load() {
    const current = ++request;
    busy.set(true); failed.set(false); message.set(""); openMenu.set(""); draft.set(null); saved.set(null);
    try {
      const value = await MobileNavigation.list();
      if (active && current === request) { saved.set(value); draft.set(value.menu); }
    } catch (e) {
      if (active && current === request) { failed.set(true); message.set(String(e)); }
    } finally { if (active && current === request) busy.set(false); }
  }
  effect(() => {
    props.profile;
    if (!props.edit) changed();
    void load();
  });
  if (!props.edit) return <TabPresentation visible={props.visible !== false}>{scroll =>
    <Scroll {...scroll} testID="more-page" class="flex-1 bg-background" contentClass="p-4 gap-3">
      <More menu={draft()} profileLabel={props.profileLabel} go={props.go} customize={props.customize}/>
      <If when={failed()}><ErrorBanner message={message()}
        action={<AppButton label={t("navigation.Reload")} onPress={load}/>}/></If>
    </Scroll>
  }</TabPresentation>;
  function reorder(zone: Zone, from: number, steps: number) {
    const old = draft();
    if (!old) return;
    const list = [...old[zone]], to = Math.max(0, Math.min(list.length - 1, from + steps));
    if (to === from) return;
    list.splice(to, 0, ...list.splice(from, 1));
    Haptics.selection();
    openMenu.set("");
    draft.set({...old, [zone]: list, warnings: []});
  }
  function change(zone: Zone, index: number, action: string) {
    if (action === "up" || action === "down") return reorder(zone, index, action === "up" ? -1 : 1);
    const old = draft();
    if (!old) return;
    const next: Menu = {bar:[...old.bar], more:[...old.more], warnings:[]};
    const [entry] = next[zone].splice(index, 1);
    if (action === "other") next[zone === "bar" ? "more" : "bar"].push(entry);
    draft.set(next);
  }
  const addable=()=>saved()?.pages.filter(p=>![...(draft()?.bar??[]),...(draft()?.more??[])].some(e=>e.page===p))??[];
  return <NavPage title={t("navigation.Edit")} popOnBack={!openMenu()}
    popOnSwipe={!openMenu()} onBackPress={() => openMenu.set("")}><Scroll class="flex-1 bg-background" contentClass="p-4 gap-3" keyboardShouldPersistTaps="handled">
    <If when={!draft() && !busy()}><AppButton icon="refresh" label={t("navigation.Reload")} onPress={load}/></If>
    <If when={draft()}>
      <Each of={["bar","more"] as Zone[]}>{section=><View class="gap-2">
        <SectionHeader title={section()==="bar"?t("navigation.BarLimit"):t("navigation.MoreEntries")}/>
        <GroupedList><Each of={draft()![section()]} key={e=>e.page}>{(entry,index)=><View>
          <EditorActions title={label(entry())} dragID={`navigation-reorder-${entry().page}`}
          subtitle={label(entry()) !== pageLabel(entry().page) ? pageLabel(entry().page) : undefined}
          move={steps => reorder(section(), index(), steps)}
          name={t("navigation.EditItem", {name: label(entry())})}
          open={openMenu()===entry().page} toggle={()=>toggle(entry().page)} items={[
            ...(index()>0?[{id:"up",label:t("navigation.Up")}]:[]),...(index()+1<draft()![section()].length?[{id:"down",label:t("navigation.Down")}]:[]),
            ...(section()==="bar"||draft()!.bar.length<4?[{id:"other",label:section()==="bar"?t("navigation.ToMore"):t("navigation.ToBar")}]:[]),
            ...(entry().page!=="Settings"?[{id:"remove",label:t("navigation.Remove")}]:[])]}
          choose={id=>{openMenu.set("");change(section(),index(),id);}}/>
          <If when={index()+1 < draft()![section()].length}><Divider/></If>
        </View>}</Each></GroupedList>
      </View>}</Each>
      <If when={addable().length}><GroupedList><EditorActions title={t("navigation.Add")} name={t("navigation.Add")}
        open={openMenu()==="add"} toggle={()=>toggle("add")} items={addable().map(id=>({id,label:pageLabel(id)}))}
        choose={id=>{openMenu.set("");draft.set({...draft()!,more:[...draft()!.more,{page:id,title:""}]});}}/></GroupedList></If>
      <Each of={draft()!.warnings}>{warning=><NoticeBar message={warning()}/>}</Each>
      <Card><SectionHeader title={t("editor.LayoutFiles")}/>
      <AppButton variant="outline" icon="download" label={t("navigation.Import")} disabled={busy()} onPress={()=>run(async()=>{
        const imported=await MobileNavigation.importFile();if(active && imported)draft.set(imported);
      })} />
      <ShareFile label={t("navigation.Export")} title="navigation_menu.yaml" file={()=>MobileNavigation.exportFile()}/>
      <AppButton icon="refresh" label={t("navigation.Restore")} disabled={busy()} onPress={()=>run(async()=>{const defaults=await MobileNavigation.defaults();if(active)draft.set(defaults);})} />
      </Card>
      <AppButton icon="check" variant="primary" label={t("navigation.Save")} disabled={busy()} onPress={()=>run(async()=>{
        const value=await MobileNavigation.save(saved()!.profile,saved()!.revision,draft()!);
        if(active){saved.set(value);draft.set(value.menu);changed.set(changed()+1);message.set(t("navigation.Saved"));}
      })} />
    </If>
  </Scroll><If when={message()}><If when={failed()} else={<NoticeBar testID="navigation-notice" message={message()}/>}> <ErrorBanner testID="navigation-error" message={message()}/> </If></If></NavPage>;
}
