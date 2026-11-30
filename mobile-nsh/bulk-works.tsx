import { cleanup, signal, Text, View } from "nsh";
import { Button, Input, MenuButton } from "nsh/base";
import { PixivRelations, WorkActivity } from "pixeval/reader";
import { type LinkTarget } from "./pixiv-links";

import { applySelection, selectable, workKey } from "./bulk-operation";
const actions = [
  { id: "public", label: "公开收藏" }, { id: "private", label: "私密收藏" },
  { id: "download", label: "加入普通下载" },
];

export function BulkWorks(props: {
  uid: string; items: LinkTarget[]; selected: string[]; select: (keys: string[]) => void;
  exit: () => void; changed: () => void; lock: (value: boolean) => void;
}) {
  const action = signal("public"), tags = signal(""), pending = signal<LinkTarget[]>([]);
  const running = signal(false), status = signal(""), stop = signal(false);
  let active = true;
  cleanup(() => { active = false; });
  const label = () => actions.find(item => item.id === action())!.label;
  const available = () => props.items.filter(selectable);
  function confirm() {
    const keys = new Set(props.selected);
    pending.set(available().filter(item => keys.has(workKey(item))));
    props.lock(true);
    status.set("");
  }
  async function apply() {
    if (running() || !pending().length) return;
    const items = pending().slice(), choice = action(), uid = props.uid, changed = props.changed;
    running.set(true); stop.set(false); pending.set([]);
    const {done, errors, firstError, remaining, bookmarkWriteAttempted} = await applySelection(uid, items, choice, tags(), {
      read: (account, target) => PixivRelations.read(account, target),
      update: (account, target, value) => PixivRelations.update(account, target, value),
      download: (account, target) => WorkActivity.download(account, target),
    }, () => !active || stop(), (count, failures) => {
      if (active) status.set(`已确认 ${count} / ${items.length}，未能确认 ${failures}`);
    });
    if (choice !== "download" && (done || bookmarkWriteAttempted)) changed();
    if (!active) return;
    props.select(remaining); running.set(false); props.lock(false);
    status.set(`已确认 ${done} / ${items.length}，未能确认 ${errors}` + (stop() ? "，已停止后续操作" : "") + (firstError ? " · " + firstError : ""));
  }
  return <View class="gap-1">
    <Text>{`已选 ${props.selected.length} / 已载入 ${available().length}`}</Text>
    <If when={!running() && !pending().length}>
      <View class="flex-row gap-1">
        <Button class="min-h-11 flex-1 justify-center" onPress={() => props.select(available().map(workKey))}><Text>全选已载入</Text></Button>
        <Button class="min-h-11 flex-1 justify-center" onPress={() => props.select(available().map(workKey).filter(key => !props.selected.includes(key)))}><Text>反选</Text></Button>
        <Button class="min-h-11 flex-1 justify-center" onPress={props.exit}><Text>取消多选</Text></Button>
      </View>
      <MenuButton class="min-h-11 justify-center" accessibilityLabel="批量操作" items={actions.map(item => ({...item,checked:item.id===action()}))}
        onSelect={({id}) => action.set(id)}><Text>{label()}</Text></MenuButton>
      <If when={action() !== "download"}><Input multiline value={tags()} placeholder="追加收藏标签，每行一个" accessibilityLabel="追加收藏标签"
        onChange={({value}) => tags.set(value)} /></If>
      <Button class="min-h-11 justify-center" disabled={!props.selected.length} onPress={confirm}><Text>检查所选操作</Text></Button>
    </If>
    <If when={pending().length}><Text>{`对 ${pending().length} 件作品执行「${label()}」？`}</Text>
      <View class="flex-row"><Button class="min-h-11 flex-1" onPress={() => { pending.set([]); props.lock(false); }}><Text>返回选择</Text></Button>
        <Button class="min-h-11 flex-1" onPress={apply}><Text>确认执行</Text></Button></View>
    </If>
    <If when={running()}><Button class="min-h-11" disabled={stop()} onPress={() => stop.set(true)}><Text>停止后续操作</Text></Button></If>
    <If when={status()}><Text>{status()}</Text></If>
  </View>;
}
