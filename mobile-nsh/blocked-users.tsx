import { t } from "nsh/i18n";
import { cleanup, List, signal, Text, View } from "nsh";
import { Button, Input, NavPage } from "nsh/base";
import { BlockedUsers, MobileAccounts } from "pixeval/reader";
import { workFilterChanges } from "./relations";

const blockErrors = ["works.InvalidAuthor", "works.InvalidProfile", "works.ProfileChanged", "works.WrongAuthor", "works.BlockChanged"] as const;
type State = Awaited<ReturnType<typeof BlockedUsers.list>>;

export function BlockedArtists() {
  const state = signal<State | null>(null), owner = signal(""), input = signal("");
  const busy = signal(false), error = signal("");
  let active = true;
  cleanup(() => {active = false;});
  async function update(action?: () => Promise<void>) {
    if (busy()) return;
    error.set(""); busy.set(true);
    try {
      if (action) {
        await action();
        workFilterChanges.notify();
      }
      const [next, accounts] = await Promise.all([BlockedUsers.list(), MobileAccounts.list()]);
      if (active) {state.set(next); owner.set(accounts.activeUid ?? "");}
    } catch (reason) {
      const message = reason instanceof Error ? reason.message : String(reason).replace(/^Error: /, "");
      const key = blockErrors.find(item => item === message);
      if (active) error.set(key ? t(key) : message);
    }
    finally { if (active) busy.set(false); }
  }
  void update();
  return <NavPage title={t("shell.BlockedUsers")}><View class="flex-1 gap-2 p-3">
    <View class="flex-row gap-2"><Input class="flex-1 min-h-11" testID="blocked-uid" accessibilityLabel={t("works.AuthorId")}
      keyboardType="number-pad" placeholder={t("works.AuthorId")} value={input()} onChange={({value}) => input.set(value)} />
      <Button class="min-h-11" disabled={busy() || !state() || !input().trim()} onPress={() => update(async () => {
        await BlockedUsers.change(state()!.profile, input(), true);
        if (active) input.set("");
      })}><Text>{t("works.Block")}</Text></Button></View>
    <If when={error()}><Text>{error()}</Text><Button class="min-h-11" disabled={busy()} onPress={() => update()}><Text>{t("navigation.Reload")}</Text></Button></If>
    <If when={state() && !state()!.items.length}><Text>{t("works.EmptyBlocked")}</Text></If>
    <List each={state()?.items ?? []} keyExtractor={user => user.id} estimatedItemSize={88}
      keyboardShouldPersistTaps="handled" style={{flex:1}}>
      {user => <View class="gap-1">
        <Text>{user().name ? user().name + " · " + user().id : "UID · " + user().id}</Text>
        <If when={user().account}><Text>{"@" + user().account}</Text></If>
        <View class="flex-row gap-2">
          <If when={owner()}><Button class="min-h-11" disabled={busy()} onPress={() => update(() => BlockedUsers.refresh(state()!.profile,owner(),user().id,user().row))}>
            <Text>{t("works.RefreshAuthor")}</Text></Button></If>
          <Button class="min-h-11" disabled={busy()} accessibilityLabel={t("works.UnblockId", { id: user().id })}
            onPress={() => update(() => BlockedUsers.change(state()!.profile,user().id,false))}><Text>{t("works.Unblock")}</Text></Button>
        </View>
      </View>}
    </List>
  </View></NavPage>;
}
