import { cleanup, computed, List, signal, Text, View } from "nsh";
import { Button, Input, MenuButton, NavPage } from "nsh/base";
import { DownloadQueue } from "pixeval/reader";

type Item = Parameters<Parameters<typeof DownloadQueue.observe>[0]>[0][number];

const states: Record<string, string> = {
  queued: "排队中", running: "下载中", paused: "已暂停", pending: "处理中",
  completed: "已完成", cancelled: "已取消", error: "下载失败",
};
const actions: Record<string, readonly [string, string] | undefined> = {
  queued: ["pause", "暂停"], running: ["pause", "暂停"], paused: ["resume", "恢复"],
  error: ["retry", "重试下载"],
};

const filters = [
  { id: "all", label: "全部状态" }, { id: "running", label: "进行中" },
  { id: "completed", label: "已完成" }, { id: "cancelled", label: "已取消" },
  { id: "error", label: "下载失败" },
];

function TaskRow(props: { item: Item }) {
  const busy = signal(false);
  const error = signal("");
  let active = true;
  cleanup(() => { active = false; });
  const action = () => actions[props.item.state];
  async function change() {
    const next = action();
    if (!next || busy()) return;
    busy.set(true);
    error.set("");
    try {
      await DownloadQueue.change(props.item.id, next[0]);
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
        <If when={action()}>
          <Button class="min-h-11 min-w-16 items-center justify-center" disabled={busy()} onPress={change}>
            <Text>{action()?.[1]}</Text>
          </Button>
        </If>
      </View>
      <If when={props.item.error}><Text>{props.item.error}</Text></If>
      <If when={error()}><Text>{error()}</Text></If>
    </View>
  );
}

export function OrdinaryDownloads() {
  const items = signal<Item[]>([]);
  const loaded = signal(false);
  const query = signal("");
  const state = signal("all");
  const visible = computed(() => {
    const keyword = query().trim().toLowerCase();
    const filter = state();
    if (!keyword && filter === "all") return items();
    return items().filter((item) =>
      (filter === "all" || item.state === filter) &&
      (!keyword || item.title.toLowerCase().includes(keyword) || item.artworkId.includes(keyword)));
  });
  let active = true;
  const stop = DownloadQueue.observe((snapshot) => {
    if (!active) return;
    items.set(snapshot);
    loaded.set(true);
  });
  cleanup(() => { active = false; stop(); });
  return (
    <NavPage title="普通下载">
      <If when={items().length > 0}>
        <View class="flex-row items-center gap-2 px-4">
          <Input testID="queue-search" class="flex-1 min-h-11" placeholder="搜索标题或作品 ID"
            accessibilityLabel="搜索标题或作品 ID" autoCapitalize="none" autoCorrect={false}
            returnKeyType="search" value={query()} onChange={({ value }) => query.set(value)} />
          <If when={query().length > 0}>
            <Button class="min-h-11 justify-center" accessibilityLabel="清除搜索" onPress={() => query.set("")}>
              <Text>清除</Text>
            </Button>
          </If>
          <MenuButton testID="queue-filter" class="min-h-11 justify-center" accessibilityLabel="筛选下载状态"
            items={filters.map((filter) => ({ ...filter, checked: state() === filter.id }))}
            onSelect={({ id }) => state.set(id)}>
            <Text>{filters.find((filter) => filter.id === state())?.label}</Text>
          </MenuButton>
        </View>
      </If>
      <If when={!loaded()}><Text class="p-4">正在读取下载队列…</Text></If>
      <If when={loaded() && !items().length}><Text class="p-4">暂无普通下载任务</Text></If>
      <If when={items().length > 0 && !visible().length}>
        <Text class="p-4">没有符合条件的下载任务</Text>
      </If>
      <List each={visible()} keyExtractor={(item) => item.id} estimatedItemSize={100} style={{ flex: 1 }}>
        {(item) => <TaskRow item={item()} />}
      </List>
    </NavPage>
  );
}
