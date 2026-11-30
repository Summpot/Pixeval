import { t } from "nsh/i18n";
import { cleanup, signal, Text, View } from "nsh";
import { Button, Input, MenuButton } from "nsh/base";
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
  return <View class="gap-1">
    <Text>{t("relations.Selected", { selected: props.selected.length, loaded: available().length })}</Text>
    <If when={!running() && !pending().length}>
      <View class="flex-row gap-1">
        <Button class="min-h-11 flex-1 justify-center" onPress={() => props.select(available().map(workKey))}><Text>{t("relations.SelectAll")}</Text></Button>
        <Button class="min-h-11 flex-1 justify-center" onPress={() => props.select(available().map(workKey).filter(key => !props.selected.includes(key)))}><Text>{t("relations.Invert")}</Text></Button>
        <Button class="min-h-11 flex-1 justify-center" onPress={props.exit}><Text>{t("relations.Exit")}</Text></Button>
      </View>
      <MenuButton class="min-h-11 justify-center" accessibilityLabel={t("relations.Action")} items={actions().map(item => ({...item,checked:item.id===action()}))}
        onSelect={({id}) => action.set(id)}><Text>{label()}</Text></MenuButton>
      <If when={action() !== "download"}><Input multiline value={tags()} placeholder={t("relations.ExtraTagLines")} accessibilityLabel={t("relations.ExtraTags")}
        onChange={({value}) => tags.set(value)} /></If>
      <Button class="min-h-11 justify-center" disabled={!props.selected.length} onPress={confirm}><Text>{t("relations.Review")}</Text></Button>
    </If>
    <If when={pending().length}><Text>{t("relations.ConfirmPrompt", { count: pending().length, action: label() })}</Text>
      <View class="flex-row"><Button class="min-h-11 flex-1" onPress={() => { pending.set([]); props.lock(false); }}><Text>{t("relations.Back")}</Text></Button>
        <Button class="min-h-11 flex-1" onPress={apply}><Text>{t("relations.Confirm")}</Text></Button></View>
    </If>
    <If when={running()}><Button class="min-h-11" disabled={stop()} onPress={() => stop.set(true)}><Text>{t("relations.Stop")}</Text></Button></If>
    <If when={status()}><Text>{status()}</Text></If>
  </View>;
}
