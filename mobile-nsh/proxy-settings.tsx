import { t } from "nsh/i18n";
import { cleanup, signal } from "nsh";
import { AppButton } from "./ui/button";
import { TextField } from "./ui/input";
import { NoticeBar } from "./ui/controls";
import { SettingGroup, SettingMenu } from "./ui/settings-group";
import { ProxySettings } from "pixeval/reader";

const modes = () => [
  {id: "system", label: t("request.System")},
  {id: "direct", label: t("request.Direct")},
  {id: "custom", label: t("request.Custom")},
];

export function ProxyPanel() {
  const prefs = signal<Awaited<ReturnType<typeof ProxySettings.read>> | null>(null);
  const busy = signal(false), notice = signal("");
  let active = true;
  cleanup(() => { active = false; });

  async function load() {
    try {
      const current = await ProxySettings.read();
      if (active) prefs.set(current);
    } catch (error) { if (active) notice.set(String(error)); }
  }
  async function save() {
    const current = prefs();
    if (!current || busy()) return;
    busy.set(true);
    try {
      await ProxySettings.save(current);
      const saved = await ProxySettings.read();
      if (active) { prefs.set(saved); notice.set(t("request.ProxySaved")); }
    } catch (error) { if (active) notice.set(String(error)); }
    finally { if (active) busy.set(false); }
  }
  void load();
  const label = () => t("request.ProxyMode", {mode:modes().find(m => m.id === prefs()?.mode)?.label ?? ""});
  return <SettingGroup testID="request-proxy" title={t("settingsUi.Proxy")}>
    <If when={prefs()}>
      <SettingMenu label={label()} disabled={busy()}
        items={modes().filter(m => m.id !== "system" || prefs()!.systemAvailable).map(m => ({...m, checked: m.id === prefs()!.mode}))}
        onSelect={({id}) => { prefs.set({...prefs()!, mode:id}); notice.set(""); }} />
      <If when={prefs()!.mode === "custom"}>
        <TextField label={t("request.Address")} testID="http-proxy" placeholder={t("request.AddressHint")} autoCorrect={false}
          autoCapitalize="none" value={prefs()!.address}
          onChange={({value}) => { prefs.set({...prefs()!, address:value}); notice.set(""); }}/>
      </If>
      <AppButton label={t("request.SaveProxy")} disabled={busy()} onPress={save}/>
    </If>
    <If when={notice()}><NoticeBar message={notice()}/></If>
    <If when={!prefs() && notice()}><AppButton label={t("request.ReloadProxy")} onPress={load}/></If>
  </SettingGroup>;
}
