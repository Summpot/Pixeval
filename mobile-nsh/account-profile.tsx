import { t } from "nsh/i18n";
import { Biography, CollectionLinks, type Collection } from "./collections";
import { cleanup, Clipboard, Scroll, signal, Text, View } from "nsh";
import { NavPage } from "nsh/base";
import { PixivAccount } from "pixeval/reader";
import { ProfileAvatar } from "./profile-avatar";
import { AppButton } from "./ui/button";
import { ErrorBanner, NoticeBar, SettingSwitchRow } from "./ui/controls";
import { Card, GroupedList, ListRow, SectionHeader } from "./ui/surface";

function message(failure: unknown) {
  return failure instanceof Error ? failure.message : String(failure);
}

export function AccountControls(props: { uid: string; showProfile: (uid: string) => void }) {
  const showAi = signal<boolean | null>(null);
  const busy = signal(false);
  const status = signal("");
  let active = true;
  cleanup(() => { active = false; });

  async function ai(value?: boolean) {
    if (busy()) return;
    busy.set(true);
    status.set("");
    try {
      const confirmed = value !== undefined
        ? await PixivAccount.setShowAi(props.uid, value)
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
    <If when={showAi() !== null}>
      <SettingSwitchRow testID="account-ai-switch" label={t("account.Show")} checked={showAi() === true}
        description={showAi() ? t("account.Showing") : t("account.Hidden")} disabled={busy()} onChange={ai} />
    </If>
    <GroupedList>
      <ListRow testID="account-ai-read" icon="eye" title={showAi() === null ? t("account.Check") : t("account.Reload")} disabled={busy()} onPress={() => ai()} />
      <ListRow testID="account-own-profile" icon="user" title={t("account.Profile")} onPress={() => props.showProfile(props.uid)} />
      <ListRow icon="copy" title={t("account.Copy")} onPress={copy} divider={false} />
    </GroupedList>
    <If when={busy()}><NoticeBar message={t("account.Contact")} /></If>
    <If when={status()}><NoticeBar message={status()} /></If>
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
    <Scroll class="flex-1 bg-background" contentClass="gap-3 p-4">
      <Card><View testID="own-profile-identity" class="flex-row items-center gap-3">
        <View testID="own-profile-avatar"><ProfileAvatar name={info()?.name ?? props.uid} url={info()?.avatar} size={56} /></View>
        <View class="flex-1 gap-1"><If when={info()}><Text role="header" class="text-xl font-semibold text-card-foreground">{info()!.name}</Text></If>
          <Text class="text-sm text-muted-foreground">{`UID · ${props.uid}`}</Text>
          <If when={info()?.handle}><Text class="text-muted-foreground">{"@" + info()!.handle}</Text></If>
          <If when={info()?.region}><Text class="text-muted-foreground">{info()!.region}</Text></If>
        </View>
      </View></Card>
      <If when={info()}>
        <If when={info()!.about}><Card><SectionHeader title={t("detailUi.Description")} /><Biography text={info()!.about!} /></Card></If>
        <If when={info()!.stats.length}><SectionHeader title={t("detailUi.Totals")} /><GroupedList>
          <Each of={info()!.stats}>{row => <ListRow title={row().label} value={row().value} accessibilityLabel={`${row().label} · ${row().value}`} />}</Each>
        </GroupedList></If>
      </If>
      <CollectionLinks target={{kind:"user", id:props.uid}} uid={props.uid} open={props.collection} />
      <If when={busy()}><NoticeBar message={t("account.Loading")} /></If>
      <If when={status()}><ErrorBanner message={status()} /></If>
      <AppButton icon="refresh" label={status() ? t("shell.Retry") : t("subscriptions.Refresh")} disabled={busy()} onPress={load} />
    </Scroll>
  </NavPage>;
}
