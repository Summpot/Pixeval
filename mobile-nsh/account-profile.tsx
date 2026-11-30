import { Biography, CollectionLinks, type Collection } from "./collections";
import { cleanup, Clipboard, Scroll, signal, Text, View } from "nsh";
import { Button, NavPage } from "nsh/base";
import { PixivAccount } from "pixeval/reader";

function message(failure: unknown) {
  return failure instanceof Error ? failure.message : String(failure);
}

export function AccountControls(props: { uid: string; showProfile: (uid: string) => void }) {
  const showAi = signal<boolean | null>(null);
  const busy = signal(false);
  const status = signal("");
  let active = true;
  cleanup(() => { active = false; });

  async function ai(change: boolean) {
    if (busy()) return;
    busy.set(true);
    status.set("");
    try {
      const confirmed = change && showAi() !== null
        ? await PixivAccount.setShowAi(props.uid, !showAi())
        : await PixivAccount.showAi(props.uid);
      if (active) showAi.set(confirmed);
    } catch (error) {
      if (active) status.set(message(error));
    } finally { if (active) busy.set(false); }
  }

  async function copy() {
    try {
      const reply = await Clipboard.writeText(props.uid);
      if (active) status.set(reply === "written" ? "已复制 UID" : reply === "requested" ? "已请求复制 UID" : "复制失败");
    } catch (failure) { if (active) status.set(message(failure)); }
  }

  return <View class="gap-2">
    <Button class="min-h-11 justify-center" onPress={() => props.showProfile(props.uid)}><Text>我的个人主页</Text></Button>
    <Button class="min-h-11 justify-center" onPress={copy}><Text>复制我的 UID</Text></Button>
    <If when={showAi() !== null}>
      <Text>{`Pixiv 账号 · ${showAi() ? "显示" : "隐藏"} AI 作品`}</Text>
      <Button class="min-h-11 justify-center" disabled={busy()} onPress={() => ai(true)}>
        <Text>{showAi() ? "隐藏 AI 作品" : "显示 AI 作品"}</Text>
      </Button>
    </If>
    <Button class="min-h-11 justify-center" disabled={busy()} onPress={() => ai(false)}>
      <Text>{showAi() === null ? "查看 AI 作品显示设置" : "刷新 AI 作品显示设置"}</Text>
    </Button>
    <If when={busy()}><Text>正在联系 Pixiv…</Text></If>
    <If when={status()}><Text>{status()}</Text></If>
  </View>;
}

export function OwnProfile(props: { uid: string; collection: (list: Collection) => void }) {
  const info = signal<Awaited<ReturnType<typeof PixivAccount.ownProfile>> | null>(null);
  const status = signal("");
  const busy = signal(false);
  let active = true;
  cleanup(() => { active = false; });
  async function load() {
    if (busy()) return;
    busy.set(true);
    status.set("");
    try {
      const next = await PixivAccount.ownProfile(props.uid);
      if (active) info.set(next);
    } catch (failure) {
      if (active) status.set(message(failure));
    } finally { if (active) busy.set(false); }
  }
  void load();
  return <NavPage title="我的个人主页">
    <Scroll class="flex-1" contentClass="gap-3 p-4">
      <Text>{`UID · ${props.uid}`}</Text>
      <If when={info()}>
        <Text class="text-xl font-semibold">{info()!.name}</Text>
        <Text>{`@${info()!.handle}`}</Text>
        <If when={info()!.region}><Text>{info()!.region}</Text></If>
        <If when={info()!.about}><Biography text={info()!.about!} /></If>
        <Each of={info()!.stats}>{(row) => <Text>{`${row().label} · ${row().value}`}</Text>}</Each>
      </If>
      <CollectionLinks target={{kind:"user", id:props.uid}} uid={props.uid} open={props.collection} />
      <If when={busy()}><Text>正在读取个人主页…</Text></If>
      <If when={status()}><Text>{status()}</Text></If>
      <Button class="min-h-11 justify-center" disabled={busy()} onPress={load}><Text>{status() ? "重试" : "刷新"}</Text></Button>
    </Scroll>
  </NavPage>;
}
