import { t } from "nsh/i18n";
import { cleanup, Scroll, signal, Text } from "nsh";
import { AlertDialog, Button, Input, NavPage } from "nsh/base";
import { MobileAccounts } from "pixeval/reader";
import { AccountControls } from "./account-profile";

export type Accounts = Awaited<ReturnType<typeof MobileAccounts.list>>;

export function profileName(list: Accounts) {
  const current = list.accounts.find(item => item.uid === list.activeUid);
  return current ? `${current.name} · ${current.uid}` : "本地访客";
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
  return (
    <NavPage title={props.login === "token" ? t("account.Token") : t("account.Title")}>
      <Scroll class="flex-1" contentClass="gap-3 p-4">
        <If when={list() && props.login !== "token"}>
          <Text>{t("account.Current", { name: list()!.activeUid ? profileName(list()!) : t("shell.Guest") })}</Text>
          <Each of={list()!.accounts}>
            {(item) => <Button class="min-h-11 justify-center" disabled={busy() || item().uid === list()!.activeUid}
              onPress={() => run(() => MobileAccounts.switch(item().uid), true)}>
              <Text>{`${item().name} · ${item().uid}`}</Text>
            </Button>}
          </Each>
          <If when={list()!.activeUid}>
            <AccountControls uid={list()!.activeUid!} showProfile={props.showProfile} />
            <Button class="min-h-11 justify-center" disabled={busy()} onPress={() => run(() => MobileAccounts.guest(), true)}><Text>{t("account.Guest")}</Text></Button>
            <Button class="min-h-11 justify-center" disabled={busy()} onPress={logout}><Text>{t("account.SignOut")}</Text></Button>
          </If>
        </If>
        <If when={props.login !== "token"}><Button class="min-h-11 justify-center" disabled={busy()} onPress={() => run(() => MobileAccounts.loginBrowser(), true)}>
          <Text>{t("account.Browser")}</Text>
        </Button></If>
        <Input class="min-h-11" masked autoFocus={props.login === "token"} autoComplete="off" autoCorrect={false} autoCapitalize="none"
          placeholder="Refresh Token" accessibilityLabel="Refresh Token" value={token()}
          onChange={({ value }) => token.set(value)} />
        <Button class="min-h-11 justify-center" disabled={busy() || !token().trim()} onPress={() => {
          const supplied = token().trim();
          token.set("");
          void run(() => MobileAccounts.login(supplied), true);
        }}><Text>{t("account.Token")}</Text></Button>
        <If when={busy()}><Text>{t("data.Busy")}</Text></If>
        <If when={error()}><Text>{error()}</Text></If>
      </Scroll>
    </NavPage>
  );
}
