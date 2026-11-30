import { cleanup, signal, Text, View } from "nsh";
import { Button, Checkbox, Input, MenuButton } from "nsh/base";
import { t } from "nsh/i18n";
import { NetworkRoutes } from "pixeval/reader";

export function NetworkRouteSettings() {
  const routes = signal<Awaited<ReturnType<typeof NetworkRoutes.read>> | null>(null);
  const expanded = signal(false), selected = signal("");
  const busy = signal(false), message = signal("");
  let active = true;
  cleanup(() => { active = false; });
  async function load() {
    try {
      const value = await NetworkRoutes.read();
      if (active) { routes.set(value); selected.set(value.hosts[0]?.host ?? ""); }
    } catch (e) { if (active) message.set(String(e)); }
  }
  async function save() {
    const value = routes();
    if (!value || busy()) return;
    busy.set(true);
    try {
      await NetworkRoutes.save(value);
      const saved = await NetworkRoutes.read();
      if (active) { routes.set(saved); message.set(t("network.Saved")); }
    } catch (e) { if (active) message.set(String(e)); }
    finally { if (active) busy.set(false); }
  }
  void load();
  return <View class="gap-2">
    <If when={routes()}>
      <Each of={["pixiv", "github"] as const}>{provider => {
        const label = () => t(provider() === "pixiv" ? "network.Pixiv" : "network.GitHub");
        const checked = () => routes()![provider()];
        return <Checkbox class="min-h-11 flex-row items-center gap-2" checked={checked()} disabled={busy()}
          accessibilityLabel={label()} indicator={<Text>{checked() ? "☑" : "☐"}</Text>}
          onChange={() => { routes.set({...routes()!, [provider()]: !checked()}); message.set(""); }}>
          <Text>{label()}</Text>
        </Checkbox>;
      }}</Each>
      <Button class="min-h-11" accessibilityState={{expanded: expanded()}} onPress={() => expanded.set(!expanded())}>
        <Text>{t("network.Custom")}</Text>
      </Button>
      <If when={expanded()}>
        <MenuButton class="min-h-11" accessibilityLabel={selected()}
          items={routes()!.hosts.map(row => ({id: row.host, label: row.host, checked: row.host === selected()}))}
          onSelect={({id}) => selected.set(id)}><Text>{selected()}</Text></MenuButton>
        <Input autoCapitalize="none" autoCorrect={false} disabled={busy()} testID="host-addresses"
          accessibilityLabel={t("network.Addresses", {host: selected()})} placeholder={t("network.Hint")}
          value={routes()!.hosts.find(row => row.host === selected())?.addresses ?? ""}
          onChange={({value}) => {
            routes.set({...routes()!, hosts: routes()!.hosts.map(row => row.host === selected() ? {...row, addresses: value} : row)});
            message.set("");
          }} />
      </If>
      <Button class="min-h-11" disabled={busy()} onPress={save}><Text>{t("network.Save")}</Text></Button>
    </If>
    <If when={message()}><Text>{message()}</Text></If>
    <If when={!routes() && message()}><Button onPress={load}><Text>{t("shell.Retry")}</Text></Button></If>
  </View>;
}
