import { t } from "nsh/i18n";
import { cleanup, signal, Text, View } from "nsh";
import { Button, Input, MenuButton } from "nsh/base";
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
  return <View class="gap-2">
    <If when={prefs()}>
      <MenuButton class="min-h-11" accessibilityLabel={label()} disabled={busy()}
        items={modes().filter(m => m.id !== "system" || prefs()!.systemAvailable).map(m => ({...m, checked: m.id === prefs()!.mode}))}
        onSelect={({id}) => { prefs.set({...prefs()!, mode:id}); notice.set(""); }}>
        <Text>{label()}</Text>
      </MenuButton>
      <If when={prefs()!.mode === "custom"}>
        <Input accessibilityLabel={t("request.Address")} testID="http-proxy" placeholder={t("request.AddressHint")} autoCorrect={false}
          autoCapitalize="none" value={prefs()!.address}
          onChange={({value}) => { prefs.set({...prefs()!, address:value}); notice.set(""); }}/>
      </If>
      <Button class="min-h-11" disabled={busy()} onPress={save}><Text>{t("request.SaveProxy")}</Text></Button>
    </If>
    <If when={notice()}><Text>{notice()}</Text></If>
    <If when={!prefs() && notice()}><Button class="min-h-11" onPress={load}><Text>{t("request.ReloadProxy")}</Text></Button></If>
  </View>;
}
