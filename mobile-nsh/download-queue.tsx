import {t} from "nsh/i18n";
import { cleanup, computed, List, Scroll, signal, Text, token, View } from "nsh";
import { AlertDialog, Checkbox, MenuButton, NavPage } from "nsh/base";
import { ExportFolder, DownloadQueue } from "pixeval/reader";
import { AppButton, IconButton } from "./ui/button";
import { Badge, Chip } from "./ui/chip";
import { EmptyState, ErrorBanner, NoticeBar, ProgressBar, Skeleton } from "./ui/controls";
import { Icon, type IconName } from "./ui/icon";
import { SearchBar } from "./ui/input";
import { Card, Divider, ListRow } from "./ui/surface";
import { ShareFile } from "./share-file";
import { type LinkTarget } from "./pixiv-links";

type Item = Parameters<Parameters<typeof DownloadQueue.observe>[0]>[0][number];

type QueueKey = Extract<Parameters<typeof t>[0], `queue.${string}`>;
const states: Record<string, QueueKey> = {
  queued: "queue.Queued", running: "queue.Running", paused: "queue.Paused", pending: "queue.Processing",
  completed: "queue.Completed", cancelled: "queue.Cancelled", error: "queue.Failed",
};
const actions: Record<string, readonly [string, QueueKey, IconName] | undefined> = {
  queued: ["pause", "queue.Pause", "pause"], running: ["pause", "queue.Pause", "pause"], paused: ["resume", "queue.Resume", "play"],
  error: ["retry", "queue.Retry", "refresh"], cancelled: ["retry", "queue.Again", "refresh"],
  completed: ["files", "queue.Files", "folder"], pending: ["cancel", "queue.Cancel", "close"],
};

const tones = {
  completed: "success", error: "danger", paused: "warning", running: "primary", pending: "primary",
} as const;
function tone(state: string) {
  return tones[state as keyof typeof tones] ?? "neutral";
}

const filters = [
  { id: "all", label: "queue.All" }, { id: "running", label: "queue.Active" },
  { id: "completed", label: "queue.Completed" }, { id: "cancelled", label: "queue.Cancelled" },
  { id: "error", label: "queue.Failed" }, { id: "paused", label: "queue.Paused" },
  { id: "queued", label: "queue.Queued" }, { id: "pending", label: "queue.Processing" },
] as const;

function TaskRow(props: {
  item: Item; open: (target: LinkTarget) => void; selecting: boolean;
  selected: boolean; toggle: () => void; disabled: boolean;
}) {
  const busy = signal(false);
  const error = signal("");
  const outputs=signal<Awaited<ReturnType<typeof DownloadQueue.outputs>>|null>(null);
  const selectedFile=signal("");
  let active = true;
  cleanup(() => { active = false; });
  const action = () => actions[props.item.state];
  const activeProgress = () => props.item.isProcessing || ["queued", "running", "pending"].includes(props.item.state);
  const status = () => t(props.item.isProcessing ? "queue.Processing" : states[props.item.state]);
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
  return <View class="px-3 pb-2">
    <Card testID={`queue-task-${props.item.artworkId}`}>
      <View class="flex-row items-center gap-2">
        <If when={props.selecting}>
          <Checkbox testID={`queue-select-${props.item.artworkId}`} class="min-w-11 min-h-11 items-center justify-center"
            disabled={props.disabled} accessibilityLabel={t("queue.Choose", {name: props.item.title})}
            checked={props.selected} onChange={props.toggle}
            indicator={<Icon name={props.selected ? "check-circle" : "plus"} size={22} color={token(props.selected ? "primary" : "muted-foreground")}/>}/>
        </If>
        <View class="flex-1 gap-1">
          <Text class="text-base font-semibold text-card-foreground">{props.item.title}</Text>
          <If when={props.item.author}><Text class="text-sm text-muted-foreground">{props.item.author}</Text></If>
        </View>
        <If when={!props.selecting}>
          <If when={action()}><IconButton icon={action()![2]} variant="tonal"
            disabled={busy()} accessibilityLabel={t(action()![1])} onPress={() => { const current = action(); if (current) void change(current[0]); }}/></If>
          <MenuButton class="min-h-11 min-w-11 items-center justify-center rounded-xl active:bg-muted" disabled={busy()}
            accessibilityLabel={t("queue.MoreFor", {name: props.item.title})}
            items={[
              ...(props.item.source ? [{id:"source", label:t("queue.Source")}] : []),
              ...(props.item.state === "completed" ? [{id:"files", label:t("queue.Files")}] : []),
              ...(["queued", "running", "paused", "pending"].includes(props.item.state) ? [{id:"cancel", label:t("queue.Cancel")}] : []),
              {id:"remove", label:t("queue.RemoveRecord"), destructive:true},
            ]} onSelect={({id}) => change(id)}>
            <Icon name="more" size={21} color={token("foreground")}/>
          </MenuButton>
        </If>
      </View>
      <View class="flex-row items-center justify-between">
        <Badge testID={`queue-state-${props.item.artworkId}-${props.item.state}`} tone={tone(props.item.state)} label={status()}/>
        <If when={props.item.progressKnown}><Text class="text-sm text-muted-foreground">{props.item.progress}%</Text></If>
      </View>
      <If when={props.item.progressKnown || activeProgress()}>
        <ProgressBar testID={`queue-progress-${props.item.artworkId}`} value={props.item.progress} indeterminate={!props.item.progressKnown}
          label={props.item.progressKnown ? t("queueUi.Progress", {name: props.item.title, value: props.item.progress})
            : t("queueUi.ProgressUnknown", {name: props.item.title, state: status()})}/>
      </If>
      <If when={props.item.error}><ErrorBanner message={props.item.error!}/></If>
      <If when={!props.selecting && outputs()}>
        <View class="gap-2">
          <Divider/>
          <View class="flex-row items-center justify-between gap-2">
            <Text role="header" class="flex-1 font-semibold text-card-foreground">{t("queue.Files")}</Text>
            <IconButton icon="close" accessibilityLabel={t("queue.HideFiles")} onPress={() => { outputs.set(null); selectedFile.set(""); }}/>
          </View>
          <If when={!outputs()!.files.length}><Text class="text-muted-foreground">{t("queue.Missing")}</Text></If>
          <Each of={outputs()!.files} key={file => file}>{(file, index) =>
            <ListRow title={file()} icon={file() === selectedFile() ? "check-circle" : "folder"}
              testID={`queue-output-${props.item.artworkId}-${index()}`} accessibilityLabel={file()}
              accessibilityState={{selected:file() === selectedFile()}} onPress={() => selectedFile.set(file())}/>
          }</Each>
          <If when={selectedFile()}>
            <ShareFile label={t("queue.ShareFile")} title={props.item.title}
              saveToFolder={async profile => {
                if (profile !== outputs()?.profile) throw new Error(t("works.ReopenFile"));
                return ExportFolder.appendDownload(profile, props.item.id, selectedFile());
              }} file={() => DownloadQueue.publishOutput(outputs()!.profile, props.item.id, selectedFile())}/>
            <AppButton variant="outline" icon="trash" label={t("queue.DeleteSelected")} disabled={busy()} onPress={() => change("delete-file")}/>
          </If>
        </View>
      </If>
      <If when={error()}><ErrorBanner message={error()}/></If>
    </Card>
  </View>;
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
  return <NavPage title={t("shell.Queue")}>
    <View class="flex-1 bg-background">
      <View class="gap-2 px-3 py-2">
        <View class="flex-row items-center gap-1">
          <SearchBar testID="queue-search" class="flex-1" placeholder={t("queue.Search")} accessibilityLabel={t("queue.Search")}
            value={query()} autoCapitalize="none" autoCorrect={false} disabled={applying()}
            clearLabel={t("queue.ClearSearch")} onClear={() => { resetSelection(); query.set(""); }}
            onChange={({value}) => { if (!applying()) { resetSelection(); query.set(value); } }}/>
          <IconButton testID="queue-multi" icon={selecting() ? "check" : "check-circle"} variant={selecting() ? "tonal" : "ghost"}
            selected={selecting()} accessibilityLabel={t(selecting() ? "queue.FinishSelection" : "queue.SelectSeveral")}
            disabled={applying() || (!selecting() && !items().length)} onPress={() => { resetSelection(); selecting.set(!selecting()); }}/>
          <IconButton testID="queue-settings" icon="settings" disabled={applying()} accessibilityLabel={t("shell.DownloadSettings")} onPress={props.settings}/>
        </View>
        <Scroll horizontal testID="queue-filter" keyboardShouldPersistTaps="handled" accessibilityLabel={t("queue.Filter")}
          style={{flexGrow:0}} contentClass="flex-row gap-2">
          <Each of={filters} key={filter => filter.id}>{filter =>
            <Chip testID={`queue-filter-${filter().id}`} label={t(filter().label)} selected={filter().id === state()} disabled={applying()}
              onPress={() => { resetSelection(); state.set(filter().id); }}/>
          }</Each>
        </Scroll>
        <If when={selecting() && items().length > 0}>
          <View class="flex-row flex-wrap items-center gap-1">
            <Text class="text-sm text-muted-foreground">{t("queue.Selected", {count:chosen().length})}</Text>
            <AppButton size="sm" variant="ghost" label={t("queue.SelectAll")} disabled={applying() || !visible().length}
              onPress={() => selected.set(new Set(visible().map(item => item.id)))}/>
            <AppButton size="sm" variant="ghost" label={t("queue.Invert")} disabled={applying() || !visible().length}
              onPress={() => selected.set(new Set(visible().filter(item => !selected().has(item.id)).map(item => item.id)))}/>
            <MenuButton accessibilityLabel={t("queue.BulkActions")} class="min-h-11 flex-row items-center gap-1 rounded-xl bg-secondary px-3" disabled={applying() || !chosen().length}
              items={[
                {id:"pause", label:t("queue.PauseSelected")}, {id:"resume", label:t("queue.ResumeSelected")},
                {id:"cancel", label:t("queue.CancelSelected")}, {id:"retry", label:t("queue.RetrySelected")},
                {id:"remove", label:t("queue.RemoveSelected"), destructive:true},
              ]} onSelect={({id}) => apply(id)}>
              <Text class="font-medium text-secondary-foreground">{t("queue.BulkActions")}</Text>
              <Icon name="chevron-down" size={16} color={token("secondary-foreground")}/>
            </MenuButton>
          </View>
        </If>
        <If when={notice()}><NoticeBar message={notice()}/></If>
        <If when={!loaded()}><Skeleton height={76}/></If>
        <If when={loaded() && !items().length}><EmptyState title={t("queue.Empty")} icon="download"/></If>
        <If when={items().length && !visible().length}><EmptyState title={t("queue.NoMatch")} icon="search"/></If>
      </View>
      <List testID="queue-list" each={visible()} keyExtractor={item => item.id} estimatedItemSize={146} keyboardShouldPersistTaps="handled" style={{flex:1}}>
        {item => <TaskRow item={item()} open={props.open} selecting={selecting()} selected={selected().has(item().id)}
          disabled={applying()} toggle={() => toggle(item().id)}/>}
      </List>
    </View>
  </NavPage>;
}
