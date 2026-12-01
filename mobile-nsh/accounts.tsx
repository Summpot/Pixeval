import { t } from "nsh/i18n";
import { cleanup, Scroll, signal, Text, View } from "nsh";
import { AlertDialog, NavPage } from "nsh/base";
import { MobileAccounts } from "pixeval/reader";
import { AccountControls } from "./account-profile";
import { ProfileAvatar } from "./profile-avatar";
import { AppButton } from "./ui/button";
import { ErrorBanner, NoticeBar } from "./ui/controls";
import { TextField } from "./ui/input";
import { Card, GroupedList, ListRow, SectionHeader } from "./ui/surface";

export type Accounts = Awaited<ReturnType<typeof MobileAccounts.list>>;

export function profileName(list: Accounts) {
  const current = list.accounts.find(item => item.uid === list.activeUid);
  return current ? `${current.name} · ${current.uid}` : t("shell.Guest");
}

export function AccountSettings(props: { changed: (next: Accounts) => void; close: () => void; showProfile: (uid: string) => void; login?: "browser" | "token" }) {
  const list = signal<Accounts | null>(null);
  const token = signal("");
  const busy = signal(false);
  const error = signal("");
  let active = true;
  cleanup(() => { active = false; token.set(""); MobileAccounts.cancelLogin(); });

  async function run(action: () => Promise<Accounts | null | undefined>, changed = false) {
    if (busy()) return;
    busy.set(true);
    error.set("");
    try {
      const next = await action();
      if (!next) {
        if (active) error.set(t("account.Cancelled"));
        return;
      }
      if (changed) props.changed(next);
      if (active) {
        list.set(next);
        if (changed) props.close();
      }
    } catch (failure) {
      if (active) error.set(failure instanceof Error ? failure.message : String(failure));
    } finally {
      if (active) busy.set(false);
    }
  }
  async function logout() {
    const answer = await AlertDialog.show({
      title: t("account.Confirm"), description: t("account.LogoutEffect"),
      closeOnEscape: true, actions: [{ id: "cancel", label: t("data.Cancel"), role: "cancel" },
        { id: "logout", label: t("account.Logout"), role: "destructive" }],
    });
    if (active && answer.action === "logout") await run(() => MobileAccounts.logout(), true);
  }
  async function open() {
    await run(() => MobileAccounts.list());
    if (active && props.login === "browser") await run(() => MobileAccounts.loginBrowser(), true);
  }
  void open();
  const current = () => list()?.accounts.find(item => item.uid === list()?.activeUid);
  return (
    <NavPage title={props.login === "token" ? t("account.Token") : t("account.Title")}>
      <Scroll testID="account-settings" class="flex-1 bg-background" contentClass="gap-3 p-4" keyboardShouldPersistTaps="handled">
        <If when={list() && props.login !== "token"}>
          <Card><View testID="account-identity" class="flex-row items-center gap-3" accessible
            accessibilityLabel={t("account.Current", {name:profileName(list()!)})}>
            <View testID="account-avatar"><ProfileAvatar name={current()?.name ?? t("shell.Guest")} url={current()?.avatar} size={52} /></View>
            <View class="flex-1 gap-1"><Text role="header" class="text-xl font-semibold text-card-foreground">{current()?.name ?? t("shell.Guest")}</Text>
              <If when={list()!.activeUid}><Text class="text-sm text-muted-foreground">{`UID · ${list()!.activeUid}`}</Text></If>
            </View>
          </View>
            <If when={list()!.activeUid}><AccountControls uid={list()!.activeUid!} showProfile={props.showProfile} /></If>
          </Card>
          <If when={list()!.accounts.length}>
            <SectionHeader title={t("accountUi.Saved")} /><GroupedList><Each of={list()!.accounts} key={item=>item.uid}>{item =>
              <ListRow testID={"account-switch-" + item().uid} title={`${item().name} · ${item().uid}`} icon={item().uid === list()!.activeUid ? "check-circle" : "user"}
                accessibilityState={{selected:item().uid === list()!.activeUid}} disabled={busy() || item().uid === list()!.activeUid}
                onPress={() => run(() => MobileAccounts.switch(item().uid), true)} />
            }</Each></GroupedList>
          </If>
          <If when={list()!.activeUid}><GroupedList>
            <ListRow title={t("account.Guest")} icon="user" disabled={busy()} onPress={() => run(() => MobileAccounts.guest(), true)} />
            <ListRow title={t("account.SignOut")} icon="back" disabled={busy()} onPress={logout} divider={false} />
          </GroupedList></If>
        </If>
        <Card>
        <If when={props.login !== "token"}><AppButton icon="link" variant="primary" label={t("account.Browser")} disabled={busy()} onPress={() => run(() => MobileAccounts.loginBrowser(), true)} /></If>
        <TextField testID="account-token" masked autoFocus={props.login === "token"} autoComplete="off" autoCorrect={false} autoCapitalize="none"
          placeholder="Refresh Token" accessibilityLabel="Refresh Token" value={token()}
          onChange={({ value }) => token.set(value)} />
        <AppButton icon="user" label={t("account.Token")} variant={props.login === "token" ? "primary" : "tonal"} disabled={busy() || !token().trim()} onPress={() => {
          const supplied = token().trim();
          token.set("");
          void run(() => MobileAccounts.login(supplied), true);
        }} /></Card>
        <If when={busy()}><NoticeBar message={t("data.Busy")} /></If>
        <If when={error()}><ErrorBanner message={error()} /></If>
      </Scroll>
    </NavPage>
  );
}
