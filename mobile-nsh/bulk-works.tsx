import { t } from "nsh/i18n";
import { cleanup, signal, Text, View } from "nsh";
import { AppButton, IconButton } from "./ui/button";
import { Chip } from "./ui/chip";
import { TextField } from "./ui/input";
import { BottomSheet } from "./ui/sheet";
import { PixivRelations, WorkActivity } from "pixeval/reader";
import { type LinkTarget } from "./pixiv-links";

import { applySelection, selectable, workKey } from "./bulk-operation";
const actions = () => [
  { id: "public", label: t("relations.BulkPublic") }, { id: "private", label: t("relations.BulkPrivate") },
  { id: "download", label: t("relations.BulkDownload") },
];

export function BulkWorks(props: {
  uid: string; items: LinkTarget[]; selected: string[]; select: (keys: string[]) => void;
  exit: () => void; changed: () => void; lock: (value: boolean) => void;
}) {
  const action = signal("public"), tags = signal(""), pending = signal<LinkTarget[]>([]);
  const editing = signal(false);
  const running = signal(false), status = signal(""), stop = signal(false);
  let active = true;
  cleanup(() => { active = false; });
  const label = () => actions().find(item => item.id === action())!.label;
  const available = () => props.items.filter(selectable);
  const progress = (done: number, total: number, errors: number) => t("relations.Progress", { done, total, errors });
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
      if (active) status.set(progress(count, items.length, failures));
    });
    if (choice !== "download" && (done || bookmarkWriteAttempted)) changed();
    if (!active) return;
    props.select(remaining); running.set(false); props.lock(false);
    status.set([progress(done, items.length, errors), stop() && t("relations.Stopped"),
      firstError === "relations.BookmarkUnconfirmed" ? t("relations.BookmarkUnconfirmed") : firstError].filter(Boolean).join(" · "));
  }
  function cancelReview() {
    pending.set([]);
    props.lock(false);
  }
  return <View testID="discover-bulk" class="mb-2 gap-1 rounded-2xl border border-input bg-card px-2 py-1 shadow">
    <View class="min-h-11 flex-row items-center gap-1">
      <Text class="flex-1 font-semibold text-card-foreground">{t("relations.Selected", {selected:props.selected.length,loaded:available().length})}</Text>
      <If when={!running() && !pending().length}>
        <IconButton icon="check-circle" accessibilityLabel={t("relations.SelectAll")} onPress={()=>props.select(available().map(workKey))}/>
        <IconButton icon="rotate" accessibilityLabel={t("relations.Invert")}
          onPress={()=>props.select(available().map(workKey).filter(key=>!props.selected.includes(key)))}/>
        <IconButton icon="close" accessibilityLabel={t("relations.Exit")} onPress={props.exit}/>
      </If>
    </View>
    <If when={!running()}>
      <View class="flex-row items-center gap-2">
        <AppButton class="flex-1" variant="outline" icon="chevron-down" label={label()} accessibilityLabel={t("relations.Action")}
          onPress={()=>editing.set(true)}/>
        <AppButton class="flex-1" testID="bulk-review" label={t("relations.Review")} disabled={!props.selected.length} onPress={confirm}/>
      </View>
    </If>
    <If when={status()}><Text class="text-sm text-muted-foreground" accessibilityLiveRegion="polite">{status()}</Text></If>
    <If when={running()}><AppButton variant="outline" disabled={stop()} label={t("relations.Stop")} onPress={()=>stop.set(true)}/></If>
    <BottomSheet open={editing()} title={t("relations.Action")} onOpenChange={editing.set}>
      <View class="flex-row flex-wrap gap-2"><Each of={actions()} key={item=>item.id}>{item=>
        <Chip label={item().label} selected={action()===item().id} onPress={()=>action.set(item().id)}/>}</Each></View>
      <If when={action()!=="download"}><TextField multiline value={tags()} label={t("relations.ExtraTags")}
        placeholder={t("relations.ExtraTagLines")} onChange={({value})=>tags.set(value)}/></If>
      <AppButton label={t("relations.Back")} onPress={()=>editing.set(false)}/>
    </BottomSheet>
    <BottomSheet open={pending().length>0} title={t("relations.Review")} onOpenChange={open=>{if(!open)cancelReview();}}>
      <Text class="text-card-foreground">{t("relations.ConfirmPrompt", {count:pending().length,action:label()})}</Text>
      <View class="flex-row gap-2"><AppButton class="flex-1" variant="outline" label={t("relations.Back")} onPress={cancelReview}/>
        <AppButton class="flex-1" label={t("relations.Confirm")} onPress={apply}/></View>
    </BottomSheet>
  </View>;
}
