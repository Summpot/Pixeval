import {t} from "nsh/i18n";
import { cleanup, computed, List, signal, Text, View } from "nsh";
import { AlertDialog, Button, Checkbox, Input, MenuButton, NavPage } from "nsh/base";
import { ExportFolder, DownloadQueue } from "pixeval/reader";
import { ShareFile } from "./share-file";
import { type LinkTarget } from "./pixiv-links";

type Item = Parameters<Parameters<typeof DownloadQueue.observe>[0]>[0][number];

type QueueKey = Extract<Parameters<typeof t>[0], `queue.${string}`>;
const states: Record<string, QueueKey> = {
  queued: "queue.Queued", running: "queue.Running", paused: "queue.Paused", pending: "queue.Processing",
  completed: "queue.Completed", cancelled: "queue.Cancelled", error: "queue.Failed",
};
const actions: Record<string, readonly [string, QueueKey] | undefined> = {
  queued: ["pause", "queue.Pause"], running: ["pause", "queue.Pause"], paused: ["resume", "queue.Resume"],
  error: ["retry", "queue.Retry"], cancelled: ["retry", "queue.Again"],
};

const filters = [
  { id: "all", label: "queue.All" }, { id: "running", label: "queue.Active" },
  { id: "completed", label: "queue.Completed" }, { id: "cancelled", label: "queue.Cancelled" },
  { id: "error", label: "queue.Failed" },
] as const;

function TaskRow(props: { item: Item; open:(target:LinkTarget)=>void }) {
  const busy = signal(false);
  const error = signal("");
  const outputs=signal<Awaited<ReturnType<typeof DownloadQueue.outputs>>|null>(null);
  const selectedFile=signal("");
  let active = true;
  cleanup(() => { active = false; });
  const action = () => actions[props.item.state];
  async function change(command: string) {
    if (busy()) return;
    const { id, title } = props.item;
    busy.set(true);
    error.set("");
    try {
      if(command==="source"){
        if(props.item.source)props.open(props.item.source);
        return;
      }
      if(command==="files"){
        const result=await DownloadQueue.outputs(id);
        if(active && props.item.id===id){outputs.set(result);selectedFile.set(result.files[0]??"");}
        return;
      }
      if(command==="delete-file"){
        const list=outputs(),file=selectedFile();
        if(!list||!file)return;
        const answer=await AlertDialog.show({title:t("queue.DeletePrompt"),description:t("queue.DeleteBody", {name:file}),closeOnEscape:true,
          actions:[{id:"keep",label:t("queue.KeepFile"),role:"cancel"},{id:"delete",label:t("queue.DeleteFile"),role:"destructive"}]});
        if(!active||props.item.id!==id||answer.action!=="delete")return;
        await DownloadQueue.deleteOutput(list.profile,id,file);
        const next=await DownloadQueue.outputs(id);
        if(active&&props.item.id===id){outputs.set(next);selectedFile.set(next.files[0]??"");}
        return;
      }
      if (command === "remove") {
        const answer = await AlertDialog.show({
          title: t("queue.RemovePrompt"),
          closeOnEscape: true,
          description: t("queue.RemoveBody", {name:title}),
          actions: [
            { id: "keep", label: t("queue.KeepRecord"), role: "cancel" },
            { id: "remove", label: t("queue.RemoveRecord"), role: "destructive" },
          ],
        });
        if (answer.action !== "remove" || !active || props.item.id !== id) return;
      }
      await DownloadQueue.change(id, command);
    } catch (failure) {
      if (active) error.set(failure instanceof Error ? failure.message : String(failure));
    } finally {
      if (active) busy.set(false);
    }
  }
  return (
    <View class="gap-1 px-4 py-2">
      <Text class="font-semibold">{props.item.title}</Text>
      <If when={props.item.author}><Text>{props.item.author}</Text></If>
      <View class="flex-row items-center justify-between">
        <Text>{t(states[props.item.state]) + (props.item.state === "running" ? ` · ${props.item.progress}%` : "")}</Text>
        <View class="flex-row items-center gap-2">
          <If when={action()}>
            <Button class="min-h-11 min-w-16 items-center justify-center" disabled={busy()}
              onPress={() => { const next = action(); if (next) void change(next[0]); }}>
              <Text>{action() ? t(action()![1]) : ""}</Text>
            </Button>
          </If>
          <MenuButton class="min-h-11 min-w-11 items-center justify-center" disabled={busy()}
            accessibilityLabel={t("queue.MoreFor", {name:props.item.title})}
            items={[
              ...(props.item.source?[{id:"source",label:t("queue.Source")}]:[]),
              ...(props.item.state==="completed"?[{id:"files",label:t("queue.Files")}]:[]),
              ...(["queued", "running", "paused", "pending"].includes(props.item.state)
                ? [{ id: "cancel", label: t("queue.Cancel") }] : []),
              { id: "remove", label: t("queue.RemoveRecord"), destructive: true },
            ]}
            onSelect={({ id }) => change(id)}>
            <Text>{t("navigation.More")}</Text>
          </MenuButton>
        </View>
      </View>
      <If when={props.item.error}><Text>{props.item.error}</Text></If>
      <If when={outputs()}><View class="gap-1">
        <If when={!outputs()!.files.length}><Text>{t("queue.Missing")}</Text></If>
        <If when={selectedFile()}><MenuButton class="min-h-11" accessibilityLabel={t("queue.ChooseFile")}
          items={outputs()!.files.map(file=>({id:file,label:file,checked:file===selectedFile()}))} onSelect={({id})=>selectedFile.set(id)}>
          <Text>{selectedFile()}</Text></MenuButton>
          <ShareFile label={t("queue.ShareFile")} title={props.item.title}
            saveToFolder={async profile => {
              if (profile !== outputs()?.profile) throw new Error(t("works.ReopenFile"));
              return ExportFolder.appendDownload(profile,props.item.id,selectedFile());
            }} file={()=>DownloadQueue.publishOutput(outputs()!.profile,props.item.id,selectedFile())}/>
          <Button class="min-h-11" disabled={busy()} onPress={()=>change("delete-file")}><Text>{t("queue.DeleteSelected")}</Text></Button>
        </If>
        <Button onPress={()=>{outputs.set(null);selectedFile.set("");}}><Text>{t("queue.HideFiles")}</Text></Button>
      </View></If>
      <If when={error()}><Text>{error()}</Text></If>
    </View>
  );
}

export function OrdinaryDownloads(props: { settings: () => void; open:(target:LinkTarget)=>void }) {
  const items = signal<Item[]>([]);
  const loaded = signal(false);
  const query = signal("");
  const state = signal("all");
  const selecting = signal(false);
  const selected = signal(new Set<string>());
  const applying = signal(false);
  const notice = signal("");
  const visible = computed(() => {
    const keyword = query().trim().toLowerCase();
    const filter = state();
    if (!keyword && filter === "all") return items();
    return items().filter((item) =>
      (filter === "all" || item.state === filter) &&
      (!keyword || item.title.toLowerCase().includes(keyword) || item.artworkId.includes(keyword)));
  });
  let active = true;
  function resetSelection() {
    selected.set(new Set<string>());
    notice.set("");
  }
  function toggle(id: string) {
    const next = new Set(selected());
    if (next.has(id)) next.delete(id);
    else next.add(id);
    selected.set(next);
  }
  const chosen = computed(() => visible().filter(item => selected().has(item.id)));
  async function apply(command: string) {
    if (applying()) return;
    const ids = chosen().map(item => item.id);
    if (!ids.length) return;
    applying.set(true);
    notice.set("");
    try {
      if (command === "remove") {
        const answer = await AlertDialog.show({
          title: t("queue.BulkRemove", {count:ids.length}),
          description: t("queue.BulkBody"),
          closeOnEscape: true,
          actions: [
            { id: "keep", label: t("queue.KeepRecord"), role: "cancel" },
            { id: "remove", label: t("queue.RemoveRecord"), role: "destructive" },
          ],
        });
        if (!active || answer.action !== "remove") return;
      }
      const changed = await DownloadQueue.changeMany(ids, command);
      if (active) {
        selected.set(new Set<string>());
        notice.set(t("queue.BulkResult", {done:changed, skipped:ids.length-changed}));
      }
    } catch (failure) {
      if (active) notice.set(failure instanceof Error ? failure.message : String(failure));
    } finally {
      if (active) applying.set(false);
    }
  }
  const stop = DownloadQueue.observe((snapshot) => {
    if (!active) return;
    items.set(snapshot);
    loaded.set(true);
  });
  cleanup(() => { active = false; stop(); });
  return (
    <NavPage title={t("shell.Queue")}>
      <Button class="min-h-11 justify-center" disabled={applying()} onPress={props.settings}><Text>{t("shell.DownloadSettings")}</Text></Button>
      <If when={items().length > 0}>
        <View class="flex-row items-center gap-2 px-4">
          <Input testID="queue-search" class="flex-1 min-h-11" placeholder={t("queue.Search")}
            accessibilityLabel={t("queue.Search")} autoCapitalize="none" autoCorrect={false}
            returnKeyType="search" value={query()}
            onChange={({ value }) => { if (!applying()) { resetSelection(); query.set(value); } }} />
          <If when={query().length > 0}>
            <Button class="min-h-11 justify-center" disabled={applying()} accessibilityLabel={t("queue.ClearSearch")}
              onPress={() => { resetSelection(); query.set(""); }}>
              <Text>{t("queue.Clear")}</Text>
            </Button>
          </If>
          <MenuButton testID="queue-filter" class="min-h-11 justify-center" disabled={applying()} accessibilityLabel={t("queue.Filter")}
            items={filters.map((filter) => ({ id:filter.id, label:t(filter.label), checked: state() === filter.id }))}
            onSelect={({ id }) => { resetSelection(); state.set(id); }}>
            <Text>{t(filters.find((filter) => filter.id === state())?.label ?? "queue.All")}</Text>
          </MenuButton>
          <Button class="min-h-11 justify-center" disabled={applying()}
            onPress={() => { resetSelection(); selecting.set(!selecting()); }}>
            <Text>{selecting() ? t("queue.FinishSelection") : t("queue.SelectSeveral")}</Text>
          </Button>
        </View>
      </If>
      <If when={selecting() && items().length > 0}>
        <View class="flex-row items-center justify-between px-4">
          <Text>{t("queue.Selected", {count:chosen().length})}</Text>
          <Button class="min-h-11 justify-center" disabled={applying() || !visible().length}
            onPress={() => selected.set(new Set(visible().map(item => item.id)))}><Text>{t("queue.SelectAll")}</Text></Button>
          <Button class="min-h-11 justify-center" disabled={applying() || !visible().length}
            onPress={() => selected.set(new Set(visible().filter(item => !selected().has(item.id)).map(item => item.id)))}>
            <Text>{t("queue.Invert")}</Text>
          </Button>
          <MenuButton accessibilityLabel={t("queue.BulkActions")} class="min-h-11 justify-center" disabled={applying() || !chosen().length}
            items={[
              { id: "pause", label: t("queue.PauseSelected") }, { id: "resume", label: t("queue.ResumeSelected") },
              { id: "cancel", label: t("queue.CancelSelected") }, { id: "retry", label: t("queue.RetrySelected") },
              { id: "remove", label: t("queue.RemoveSelected"), destructive: true },
            ]} onSelect={({ id }) => apply(id)}><Text>{t("queue.BulkActions")}</Text></MenuButton>
        </View>
      </If>
      <If when={notice()}><Text class="px-4">{notice()}</Text></If>
      <If when={!loaded()}><Text class="p-4">{t("queue.Loading")}</Text></If>
      <If when={loaded() && !items().length}><Text class="p-4">{t("queue.Empty")}</Text></If>
      <If when={items().length > 0 && !visible().length}>
        <Text class="p-4">{t("queue.NoMatch")}</Text>
      </If>
      <List each={visible()} keyExtractor={(item) => item.id} estimatedItemSize={100} keyboardShouldPersistTaps="handled" style={{ flex: 1 }}>
        {(item) => (
          <View>
            <If when={selecting()}>
              <Checkbox class="min-h-16 flex-row items-center gap-2 px-4" disabled={applying()}
                accessibilityLabel={t("queue.Choose", {name:item().title})} checked={selected().has(item().id)}
                indicator={<Text>{selected().has(item().id) ? "☑" : "☐"}</Text>}
                onChange={() => toggle(item().id)}>
                <View><Text>{item().title}</Text><Text>{t(states[item().state])}</Text></View>
              </Checkbox>
            </If>
            <If when={!selecting()}><TaskRow item={item()} open={props.open}/></If>
          </View>
        )}
      </List>
    </NavPage>
  );
}
