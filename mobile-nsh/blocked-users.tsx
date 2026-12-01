import { t } from "nsh/i18n";
import { cleanup, List, signal, Text, View } from "nsh";
import { NavPage } from "nsh/base";
import { BlockedUsers, MobileAccounts } from "pixeval/reader";
import { workFilterChanges } from "./relations";
import { AppButton, IconButton } from "./ui/button";
import { EmptyState, ErrorBanner } from "./ui/controls";
import { TextField } from "./ui/input";
import { Card, Divider } from "./ui/surface";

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
  return <NavPage title={t("shell.BlockedUsers")}><View class="flex-1 gap-3 bg-background p-3">
    <Card><TextField testID="blocked-uid" label={t("works.AuthorId")}
      keyboardType="number-pad" placeholder={t("works.AuthorId")} value={input()} onChange={({value}) => input.set(value)} />
      <AppButton testID="blocked-add" variant="primary" icon="plus" label={t("works.Block")} disabled={busy() || !state() || !input().trim()} onPress={() => update(async () => {
        await BlockedUsers.change(state()!.profile, input(), true);
        if (active) input.set("");
      })} /></Card>
    <If when={error()}><ErrorBanner message={error()} action={<AppButton icon="refresh" label={t("navigation.Reload")} disabled={busy()} onPress={() => update()} />} /></If>
    <If when={state() && !state()!.items.length}><EmptyState icon="users" title={t("works.EmptyBlocked")} /></If>
    <List each={state()?.items ?? []} keyExtractor={user => user.id} estimatedItemSize={88}
      keyboardShouldPersistTaps="handled" style={{flex:1}}>
      {user => <View class="bg-card px-3"><View class="flex-row flex-wrap items-center gap-2 py-2">
        <View class="flex-1 gap-1"><Text class="font-semibold text-card-foreground">{user().name ? user().name + " · " + user().id : "UID · " + user().id}</Text>
          <If when={user().account}><Text class="text-sm text-muted-foreground">{"@" + user().account}</Text></If>
        </View>
        <If when={owner()}><IconButton icon="refresh" accessibilityLabel={t("works.RefreshAuthor")} disabled={busy()}
          onPress={() => update(() => BlockedUsers.refresh(state()!.profile,owner(),user().id,user().row))} /></If>
        <AppButton variant="outline" size="sm" label={t("works.Unblock")} disabled={busy()} accessibilityLabel={t("works.UnblockId", {id:user().id})}
          onPress={() => update(() => BlockedUsers.change(state()!.profile,user().id,false))} />
        </View><Divider />
      </View>}
    </List>
  </View></NavPage>;
}
