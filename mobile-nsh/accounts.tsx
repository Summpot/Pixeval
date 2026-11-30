import { cleanup, Scroll, signal, Text } from "nsh";
import { AlertDialog, Button, Input, NavPage } from "nsh/base";
import { MobileAccounts } from "pixeval/reader";
import { AccountControls } from "./account-profile";

export type Accounts = Awaited<ReturnType<typeof MobileAccounts.list>>;

export function profileName(list: Accounts) {
  const current = list.accounts.find(item => item.uid === list.activeUid);
  return current ? `${current.name} · ${current.uid}` : "本地访客";
}

export function AccountSettings(props: { changed: (next: Accounts) => void; close: () => void; showProfile: (uid: string) => void }) {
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
        if (active) error.set("授权已取消或浏览器未返回结果，可重试或使用 Refresh Token 登录");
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
      title: "退出此账号？", description: "将移除此账号在本机的登录凭据。已下载的作品仍保存在该账号的资料中。",
      closeOnEscape: true, actions: [{ id: "cancel", label: "取消", role: "cancel" },
        { id: "logout", label: "退出", role: "destructive" }],
    });
    if (active && answer.action === "logout") await run(() => MobileAccounts.logout(), true);
  }
  void run(() => MobileAccounts.list());
  return (
    <NavPage title="账号">
      <Scroll class="flex-1" contentClass="gap-3 p-4">
        <If when={list()}>
          <Text>{`当前资料 · ${profileName(list()!)}`}</Text>
          <Each of={list()!.accounts}>
            {(item) => <Button class="min-h-11 justify-center" disabled={busy() || item().uid === list()!.activeUid}
              onPress={() => run(() => MobileAccounts.switch(item().uid), true)}>
              <Text>{`${item().name} · ${item().uid}`}</Text>
            </Button>}
          </Each>
          <If when={list()!.activeUid}>
            <AccountControls uid={list()!.activeUid!} showProfile={props.showProfile} />
            <Button class="min-h-11 justify-center" disabled={busy()} onPress={() => run(() => MobileAccounts.guest(), true)}><Text>使用本地访客资料</Text></Button>
            <Button class="min-h-11 justify-center" disabled={busy()} onPress={logout}><Text>退出此账号</Text></Button>
          </If>
        </If>
        <Button class="min-h-11 justify-center" disabled={busy()} onPress={() => run(() => MobileAccounts.loginBrowser(), true)}>
          <Text>使用浏览器登录 Pixiv</Text>
        </Button>
        <Input class="min-h-11" masked autoComplete="off" autoCorrect={false} autoCapitalize="none"
          placeholder="Refresh Token" accessibilityLabel="Refresh Token" value={token()}
          onChange={({ value }) => token.set(value)} />
        <Button class="min-h-11 justify-center" disabled={busy() || !token().trim()} onPress={() => {
          const supplied = token().trim();
          token.set("");
          void run(() => MobileAccounts.login(supplied), true);
        }}><Text>使用 Refresh Token 登录</Text></Button>
        <If when={busy()}><Text>正在处理…</Text></If>
        <If when={error()}><Text>{error()}</Text></If>
      </Scroll>
    </NavPage>
  );
}
