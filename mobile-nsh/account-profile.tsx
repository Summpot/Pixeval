import { t } from "nsh/i18n";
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
      if (active) status.set(reply === "written" ? t("account.Copied") : reply === "requested" ? t("account.Requested") : t("account.CopyFailed"));
    } catch (failure) { if (active) status.set(message(failure)); }
  }

  return <View class="gap-2">
    <Button class="min-h-11 justify-center" onPress={() => props.showProfile(props.uid)}><Text>{t("account.Profile")}</Text></Button>
    <Button class="min-h-11 justify-center" onPress={copy}><Text>{t("account.Copy")}</Text></Button>
    <If when={showAi() !== null}>
      <Text>{showAi() ? t("account.Showing") : t("account.Hidden")}</Text>
      <Button class="min-h-11 justify-center" disabled={busy()} onPress={() => ai(true)}>
        <Text>{showAi() ? t("account.Hide") : t("account.Show")}</Text>
      </Button>
    </If>
    <Button class="min-h-11 justify-center" disabled={busy()} onPress={() => ai(false)}>
      <Text>{showAi() === null ? t("account.Check") : t("account.Reload")}</Text>
    </Button>
    <If when={busy()}><Text>{t("account.Contact")}</Text></If>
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
  return <NavPage title={t("account.Profile")}>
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
      <If when={busy()}><Text>{t("account.Loading")}</Text></If>
      <If when={status()}><Text>{status()}</Text></If>
      <Button class="min-h-11 justify-center" disabled={busy()} onPress={load}><Text>{status() ? t("shell.Retry") : t("subscriptions.Refresh")}</Text></Button>
    </Scroll>
  </NavPage>;
}
