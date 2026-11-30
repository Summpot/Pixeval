import { cleanup, computed, List, signal, Text, View } from "nsh";
import { AlertDialog, Button, Checkbox, Input, MenuButton, NavPage } from "nsh/base";
import { ExportFolder, DownloadQueue } from "pixeval/reader";
import { ShareFile } from "./share-file";
import { type LinkTarget } from "./pixiv-links";

type Item = Parameters<Parameters<typeof DownloadQueue.observe>[0]>[0][number];

const states: Record<string, string> = {
  queued: "排队中", running: "下载中", paused: "已暂停", pending: "处理中",
  completed: "已完成", cancelled: "已取消", error: "下载失败",
};
const actions: Record<string, readonly [string, string] | undefined> = {
  queued: ["pause", "暂停"], running: ["pause", "暂停"], paused: ["resume", "恢复"],
  error: ["retry", "重试下载"], cancelled: ["retry", "重新下载"],
};

const filters = [
  { id: "all", label: "全部状态" }, { id: "running", label: "进行中" },
  { id: "completed", label: "已完成" }, { id: "cancelled", label: "已取消" },
  { id: "error", label: "下载失败" },
];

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
        const answer=await AlertDialog.show({title:"删除这个下载文件？",description:file+" 将从本机删除。下载记录和其他文件将保留。",closeOnEscape:true,
          actions:[{id:"keep",label:"保留文件",role:"cancel"},{id:"delete",label:"删除文件",role:"destructive"}]});
        if(!active||props.item.id!==id||answer.action!=="delete")return;
        await DownloadQueue.deleteOutput(list.profile,id,file);
        const next=await DownloadQueue.outputs(id);
        if(active&&props.item.id===id){outputs.set(next);selectedFile.set(next.files[0]??"");}
        return;
      }
      if (command === "remove") {
        const answer = await AlertDialog.show({
          title: "移除下载记录？",
          closeOnEscape: true,
          description: `《${title}》将从队列移除，未完成的传输会停止。已下载的文件会保留。`,
          actions: [
            { id: "keep", label: "保留记录", role: "cancel" },
            { id: "remove", label: "移除记录", role: "destructive" },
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
        <Text>{states[props.item.state] + (props.item.state === "running" ? ` · ${props.item.progress}%` : "")}</Text>
        <View class="flex-row items-center gap-2">
          <If when={action()}>
            <Button class="min-h-11 min-w-16 items-center justify-center" disabled={busy()}
              onPress={() => { const next = action(); if (next) void change(next[0]); }}>
              <Text>{action()?.[1]}</Text>
            </Button>
          </If>
          <MenuButton class="min-h-11 min-w-11 items-center justify-center" disabled={busy()}
            accessibilityLabel={`《${props.item.title}》的更多操作`}
            items={[
              ...(props.item.source?[{id:"source",label:"查看原作品"}]:[]),
              ...(props.item.state==="completed"?[{id:"files",label:"查看下载文件"}]:[]),
              ...(["queued", "running", "paused", "pending"].includes(props.item.state)
                ? [{ id: "cancel", label: "取消下载" }] : []),
              { id: "remove", label: "移除记录", destructive: true },
            ]}
            onSelect={({ id }) => change(id)}>
            <Text>更多</Text>
          </MenuButton>
        </View>
      </View>
      <If when={props.item.error}><Text>{props.item.error}</Text></If>
      <If when={outputs()}><View class="gap-1">
        <If when={!outputs()!.files.length}><Text>此任务没有可用的本地文件</Text></If>
        <If when={selectedFile()}><MenuButton class="min-h-11" accessibilityLabel="选择下载文件"
          items={outputs()!.files.map(file=>({id:file,label:file,checked:file===selectedFile()}))} onSelect={({id})=>selectedFile.set(id)}>
          <Text>{selectedFile()}</Text></MenuButton>
          <ShareFile label="分享下载文件" title={props.item.title}
            saveToFolder={async profile => {
              if (profile !== outputs()?.profile) throw new Error("资料已切换，请重新打开下载文件");
              return ExportFolder.appendDownload(profile,props.item.id,selectedFile());
            }} file={()=>DownloadQueue.publishOutput(outputs()!.profile,props.item.id,selectedFile())}/>
          <Button class="min-h-11" disabled={busy()} onPress={()=>change("delete-file")}><Text>删除所选文件</Text></Button>
        </If>
        <Button onPress={()=>{outputs.set(null);selectedFile.set("");}}><Text>收起文件</Text></Button>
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
          title: `移除 ${ids.length} 条下载记录？`,
          description: "未完成的传输会停止，已下载的文件会保留。",
          closeOnEscape: true,
          actions: [
            { id: "keep", label: "保留记录", role: "cancel" },
            { id: "remove", label: "移除记录", role: "destructive" },
          ],
        });
        if (!active || answer.action !== "remove") return;
      }
      const changed = await DownloadQueue.changeMany(ids, command);
      if (active) {
        selected.set(new Set<string>());
        notice.set(`已处理 ${changed} 项，跳过 ${ids.length - changed} 项`);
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
    <NavPage title="普通下载">
      <Button class="min-h-11 justify-center" disabled={applying()} onPress={props.settings}><Text>下载设置</Text></Button>
      <If when={items().length > 0}>
        <View class="flex-row items-center gap-2 px-4">
          <Input testID="queue-search" class="flex-1 min-h-11" placeholder="搜索标题或作品 ID"
            accessibilityLabel="搜索标题或作品 ID" autoCapitalize="none" autoCorrect={false}
            returnKeyType="search" value={query()}
            onChange={({ value }) => { if (!applying()) { resetSelection(); query.set(value); } }} />
          <If when={query().length > 0}>
            <Button class="min-h-11 justify-center" disabled={applying()} accessibilityLabel="清除搜索"
              onPress={() => { resetSelection(); query.set(""); }}>
              <Text>清除</Text>
            </Button>
          </If>
          <MenuButton testID="queue-filter" class="min-h-11 justify-center" disabled={applying()} accessibilityLabel="筛选下载状态"
            items={filters.map((filter) => ({ ...filter, checked: state() === filter.id }))}
            onSelect={({ id }) => { resetSelection(); state.set(id); }}>
            <Text>{filters.find((filter) => filter.id === state())?.label}</Text>
          </MenuButton>
          <Button class="min-h-11 justify-center" disabled={applying()}
            onPress={() => { resetSelection(); selecting.set(!selecting()); }}>
            <Text>{selecting() ? "结束多选" : "多选"}</Text>
          </Button>
        </View>
      </If>
      <If when={selecting() && items().length > 0}>
        <View class="flex-row items-center justify-between px-4">
          <Text>{`已选 ${chosen().length} 项`}</Text>
          <Button class="min-h-11 justify-center" disabled={applying() || !visible().length}
            onPress={() => selected.set(new Set(visible().map(item => item.id)))}><Text>全选</Text></Button>
          <Button class="min-h-11 justify-center" disabled={applying() || !visible().length}
            onPress={() => selected.set(new Set(visible().filter(item => !selected().has(item.id)).map(item => item.id)))}>
            <Text>反选</Text>
          </Button>
          <MenuButton accessibilityLabel="批量操作" class="min-h-11 justify-center" disabled={applying() || !chosen().length}
            items={[
              { id: "pause", label: "暂停所选" }, { id: "resume", label: "恢复所选" },
              { id: "cancel", label: "取消所选下载" }, { id: "retry", label: "重试所选" },
              { id: "remove", label: "移除所选记录", destructive: true },
            ]} onSelect={({ id }) => apply(id)}><Text>批量操作</Text></MenuButton>
        </View>
      </If>
      <If when={notice()}><Text class="px-4">{notice()}</Text></If>
      <If when={!loaded()}><Text class="p-4">正在读取下载队列…</Text></If>
      <If when={loaded() && !items().length}><Text class="p-4">暂无普通下载任务</Text></If>
      <If when={items().length > 0 && !visible().length}>
        <Text class="p-4">没有符合条件的下载任务</Text>
      </If>
      <List each={visible()} keyExtractor={(item) => item.id} estimatedItemSize={100} keyboardShouldPersistTaps="handled" style={{ flex: 1 }}>
        {(item) => (
          <View>
            <If when={selecting()}>
              <Checkbox class="min-h-16 flex-row items-center gap-2 px-4" disabled={applying()}
                accessibilityLabel={`选择《${item().title}》`} checked={selected().has(item().id)}
                indicator={<Text>{selected().has(item().id) ? "☑" : "☐"}</Text>}
                onChange={() => toggle(item().id)}>
                <View><Text>{item().title}</Text><Text>{states[item().state]}</Text></View>
              </Checkbox>
            </If>
            <If when={!selecting()}><TaskRow item={item()} open={props.open}/></If>
          </View>
        )}
      </List>
    </NavPage>
  );
}
