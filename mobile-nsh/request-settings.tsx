import { t } from "nsh/i18n";
import { cleanup, Scroll, signal, Text } from "nsh";
import { Button, Input, MenuButton, NavPage, Slider } from "nsh/base";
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
      <Scroll class="flex-1" contentClass="gap-4 p-4" keyboardShouldPersistTaps="handled">
        <If when={value()}>
          <Text>{t("request.Cooldown", {ms:value()!.cooldownMs})}</Text>
          <Slider class="min-h-11" accessibilityLabel={t("request.CooldownLabel")} disabled={busy()}
            min={0} max={5000} step={100} value={value()!.cooldownMs}
            onChange={({ value: next }) => { value.set({ ...value()!, cooldownMs: Number(next) }); message.set(""); }} />
          <MenuButton class="min-h-11 justify-center" accessibilityLabel={targetLabel()} disabled={busy()}
            items={targets.map(item => ({ ...item, checked: item.id === value()!.targetFilter }))}
            onSelect={({ id }) => { value.set({ ...value()!, targetFilter: id }); message.set(""); }}>
            <Text>{targetLabel()}</Text>
          </MenuButton>
          <Text>{t("request.Mirror")}</Text>
          <Input testID="image-mirror" accessibilityLabel={t("request.Mirror")} placeholder={t("request.MirrorHint")}
            autoCapitalize="none" autoCorrect={false} value={value()!.imageMirror}
            onChange={({value: host}) => { value.set({...value()!, imageMirror: host}); message.set(""); }} />
          <Button class="min-h-11 justify-center" disabled={busy()} onPress={save}><Text>{t("request.Save")}</Text></Button>
          <If when={value()!.cookieAllowed}>
            <Text>{value()!.cookieSaved ? t("request.HasCookie") : t("request.NoCookie")}</Text>
            <Input masked autoComplete="off" autoCorrect={false} autoCapitalize="none"
              testID="profile-cookie" accessibilityLabel={t("request.NewCookie")} placeholder={t("request.CookieHint")}
              value={cookie()} onChange={({value: next}) => cookie.set(next)} />
            <Button class="min-h-11" disabled={busy() || !cookie()} onPress={() => changeCookie(false)}><Text>{t("request.SaveCookie")}</Text></Button>
            <If when={value()!.cookieSaved}><Button class="min-h-11" disabled={busy()} onPress={() => changeCookie(true)}><Text>{t("request.RemoveCookie")}</Text></Button></If>
          </If>
        </If>
        <ProxyPanel />
        <NetworkRouteSettings />
        <If when={busy()}><Text>{t("request.Working")}</Text></If>
        <If when={message()}><Text>{message()}</Text></If>
        <If when={!busy() && !value()}><Button class="min-h-11" onPress={load}><Text>{t("shell.Retry")}</Text></Button></If>
      </Scroll>
    </NavPage>
  );
}
