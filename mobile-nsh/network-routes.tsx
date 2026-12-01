import { cleanup, signal } from "nsh";
import { AppButton } from "./ui/button";
import { NoticeBar, SettingSwitchRow } from "./ui/controls";
import { TextField } from "./ui/input";
import { SettingGroup, SettingMenu } from "./ui/settings-group";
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
  return <SettingGroup title={t("settingsUi.Routes")} testID="network-routes">
    <If when={routes()}>
      <Each of={["pixiv", "github"] as const}>{provider => {
        const label = () => t(provider() === "pixiv" ? "network.Pixiv" : "network.GitHub");
        const checked = () => routes()![provider()];
        return <SettingSwitchRow label={label()} checked={checked()} disabled={busy()} testID={"fronting-" + provider()}
          onChange={enabled => { routes.set({...routes()!, [provider()]: enabled}); message.set(""); }}/>;
      }}</Each>
      <AppButton variant="outline" icon="settings" label={t("network.Custom")} accessibilityState={{expanded: expanded()}} onPress={() => expanded.set(!expanded())}/>
      <If when={expanded()}>
        <SettingMenu label={selected()}
          items={routes()!.hosts.map(row => ({id: row.host, label: row.host, checked: row.host === selected()}))}
          onSelect={({id}) => selected.set(id)} />
        <TextField autoCapitalize="none" autoCorrect={false} disabled={busy()} testID="host-addresses"
          label={t("network.Addresses", {host: selected()})} placeholder={t("network.Hint")}
          value={routes()!.hosts.find(row => row.host === selected())?.addresses ?? ""}
          onChange={({value}) => {
            routes.set({...routes()!, hosts: routes()!.hosts.map(row => row.host === selected() ? {...row, addresses: value} : row)});
            message.set("");
          }} />
      </If>
      <AppButton label={t("network.Save")} disabled={busy()} onPress={save}/>
    </If>
    <If when={message()}><NoticeBar message={message()}/></If>
    <If when={!routes() && message()}><AppButton label={t("shell.Retry")} onPress={load}/></If>
  </SettingGroup>;
}
