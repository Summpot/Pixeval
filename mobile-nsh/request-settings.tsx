import { t } from "nsh/i18n";
import { cleanup, Scroll, signal, Text } from "nsh";
import { NavPage } from "nsh/base";
import { AppButton } from "./ui/button";
import { TextField } from "./ui/input";
import { NoticeBar } from "./ui/controls";
import { ReaderSlider } from "./ui/reader-slider";
import { SettingGroup, SettingMenu } from "./ui/settings-group";
import { RequestSettings } from "pixeval/reader";
import { ProxyPanel } from "./proxy-settings";
import { NetworkRouteSettings } from "./network-routes";

const targets = [{ id: "for_android", label: "Android" }, { id: "for_ios", label: "iOS" }];

export function ApiSettings() {
  const value = signal<Awaited<ReturnType<typeof RequestSettings.read>> | null>(null);
  const busy = signal(false);
  const message = signal("");
  const cookie = signal("");
  const targetLabel = () => t("request.Target", {platform:targets.find(item => item.id === value()?.targetFilter)?.label ?? ""});
  let active = true;
  cleanup(() => { active = false; cookie.set(""); });

  async function load() {
    busy.set(true);
    message.set("");
    try {
      const preferences = await RequestSettings.read();
      if (active) value.set(preferences);
    } catch (failure) {
      if (active) message.set(failure instanceof Error ? failure.message : String(failure));
    } finally { if (active) busy.set(false); }
  }
  async function save() {
    const preferences = value();
    if (busy() || !preferences) return;
    busy.set(true);
    message.set("");
    try {
      await RequestSettings.save(preferences);
      if (active) message.set(t("request.Saved"));
    } catch (failure) {
      if (active) message.set(failure instanceof Error ? failure.message : String(failure));
    } finally { if (active) busy.set(false); }
  }
  async function changeCookie(remove: boolean) {
    const prefs = value();
    if (!prefs || busy()) return;
    busy.set(true);
    message.set("");
    try {
      await RequestSettings.setCookie(prefs.profile, remove ? null : cookie());
      if (active) {
        cookie.set("");
        value.set({...prefs, cookieSaved: !remove});
        message.set(remove ? t("request.CookieRemoved") : t("request.CookieSaved"));
      }
    } catch (failure) {
      if (active) message.set(failure instanceof Error ? failure.message : String(failure));
    } finally { if (active) busy.set(false); }
  }
  void load();
  return (
    <NavPage title={t("shell.Api")}>
      <Scroll class="flex-1 bg-background" contentClass="gap-4 p-4" keyboardShouldPersistTaps="handled">
        <If when={value()}>
          <SettingGroup title={t("settingsUi.Requests")} testID="api-settings">
          <Text class="text-card-foreground" testID="request-cooldown-value">{t("request.Cooldown", {ms:value()!.cooldownMs})}</Text>
          <ReaderSlider testID="request-cooldown" accessibilityLabel={t("request.CooldownLabel")} disabled={busy()}
            min={0} max={5000} step={100} value={value()!.cooldownMs}
            onChange={({ value: next }) => { value.set({ ...value()!, cooldownMs: Number(next) }); message.set(""); }} />
          <SettingMenu testID="request-target" label={targetLabel()} disabled={busy()}
            items={targets.map(item => ({ ...item, checked: item.id === value()!.targetFilter }))}
            onSelect={({ id }) => { value.set({ ...value()!, targetFilter: id }); message.set(""); }}/>
          <TextField testID="image-mirror" label={t("request.Mirror")} placeholder={t("request.MirrorHint")}
            autoCapitalize="none" autoCorrect={false} value={value()!.imageMirror}
            onChange={({value: host}) => { value.set({...value()!, imageMirror: host}); message.set(""); }} />
          <AppButton testID="request-save" variant="primary" label={t("request.Save")} disabled={busy()} onPress={save}/>
          </SettingGroup>
          <If when={message()}><NoticeBar message={message()}/></If>
          <If when={value()!.cookieAllowed}>
            <SettingGroup title={t("settingsUi.Cookie")} testID="cookie-settings">
            <Text class="text-muted-foreground">{value()!.cookieSaved ? t("request.HasCookie") : t("request.NoCookie")}</Text>
            <TextField masked autoComplete="off" autoCorrect={false} autoCapitalize="none"
              testID="profile-cookie" label={t("request.NewCookie")} placeholder={t("request.CookieHint")}
              value={cookie()} onChange={({value: next}) => cookie.set(next)} />
            <AppButton label={t("request.SaveCookie")} disabled={busy() || !cookie()} onPress={() => changeCookie(false)}/>
            <If when={value()!.cookieSaved}><AppButton variant="outline" label={t("request.RemoveCookie")} disabled={busy()} onPress={() => changeCookie(true)}/></If>
            </SettingGroup>
          </If>
        </If>
        <ProxyPanel />
        <NetworkRouteSettings />
        <If when={busy()}><NoticeBar message={t("request.Working")}/></If>
        <If when={!value() && message()}><NoticeBar message={message()}/></If>
        <If when={!busy() && !value()}><AppButton label={t("shell.Retry")} onPress={load}/></If>
      </Scroll>
    </NavPage>
  );
}
