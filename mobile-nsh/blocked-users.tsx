import { cleanup, List, signal, Text, View } from "nsh";
import { Button, Input, NavPage } from "nsh/base";
import { BlockedUsers, MobileAccounts } from "pixeval/reader";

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
      if (action) await action();
      const [next, accounts] = await Promise.all([BlockedUsers.list(), MobileAccounts.list()]);
      if (active) {state.set(next); owner.set(accounts.activeUid ?? "");}
    } catch (reason) { if (active) error.set(String(reason)); }
    finally { if (active) busy.set(false); }
  }
  void update();
  return <NavPage title="屏蔽作者"><View class="flex-1 gap-2 p-3">
    <View class="flex-row gap-2"><Input class="flex-1 min-h-11" testID="blocked-uid" accessibilityLabel="作者 UID"
      keyboardType="number-pad" placeholder="作者 UID" value={input()} onChange={({value}) => input.set(value)} />
      <Button class="min-h-11" disabled={busy() || !state() || !input().trim()} onPress={() => update(async () => {
        await BlockedUsers.change(state()!.profile, input(), true);
        if (active) input.set("");
      })}><Text>添加屏蔽</Text></Button></View>
    <If when={error()}><Text>{error()}</Text><Button class="min-h-11" disabled={busy()} onPress={() => update()}><Text>重新读取</Text></Button></If>
    <If when={state() && !state()!.items.length}><Text>暂无屏蔽作者</Text></If>
    <List each={state()?.items ?? []} keyExtractor={user => user.id} estimatedItemSize={88} style={{flex:1}}>
      {user => <View class="gap-1">
        <Text>{user().name ? user().name + " · " + user().id : "UID · " + user().id}</Text>
        <If when={user().account}><Text>{"@" + user().account}</Text></If>
        <View class="flex-row gap-2">
          <If when={owner()}><Button class="min-h-11" disabled={busy()} onPress={() => update(() => BlockedUsers.refresh(state()!.profile,owner(),user().id,user().row))}>
            <Text>刷新作者资料</Text></Button></If>
          <Button class="min-h-11" disabled={busy()} accessibilityLabel={`解除屏蔽 ${user().id}`}
            onPress={() => update(() => BlockedUsers.change(state()!.profile,user().id,false))}><Text>解除屏蔽</Text></Button>
        </View>
      </View>}
    </List>
  </View></NavPage>;
}
