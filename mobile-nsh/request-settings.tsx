import { cleanup, Scroll, signal, Text } from "nsh";
import { Button, Input, MenuButton, NavPage, Slider } from "nsh/base";
import { RequestSettings } from "pixeval/reader";
import { ProxyPanel } from "./proxy-settings";

const targets = [{ id: "for_android", label: "Android" }, { id: "for_ios", label: "iOS" }];

export function ApiSettings() {
  const value = signal<Awaited<ReturnType<typeof RequestSettings.read>> | null>(null);
  const busy = signal(false);
  const message = signal("");
  const cookie = signal("");
  const targetLabel = () => `目标平台 · ${targets.find(item => item.id === value()?.targetFilter)?.label ?? ""}`;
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
      if (active) message.set("已保存 API 请求设置");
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
        message.set(remove ? "已移除账号 Cookie" : "已保存账号 Cookie");
      }
    } catch (failure) {
      if (active) message.set(failure instanceof Error ? failure.message : String(failure));
    } finally { if (active) busy.set(false); }
  }
  void load();
  return (
    <NavPage title="API 请求设置">
      <Scroll class="flex-1" contentClass="gap-4 p-4" keyboardShouldPersistTaps="handled">
        <If when={value()}>
          <Text>{`请求冷却 · ${value()!.cooldownMs} 毫秒`}</Text>
          <Slider class="min-h-11" accessibilityLabel="请求冷却时间" disabled={busy()}
            min={0} max={5000} step={100} value={value()!.cooldownMs}
            onChange={({ value: next }) => { value.set({ ...value()!, cooldownMs: Number(next) }); message.set(""); }} />
          <MenuButton class="min-h-11 justify-center" accessibilityLabel={targetLabel()} disabled={busy()}
            items={targets.map(item => ({ ...item, checked: item.id === value()!.targetFilter }))}
            onSelect={({ id }) => { value.set({ ...value()!, targetFilter: id }); message.set(""); }}>
            <Text>{targetLabel()}</Text>
          </MenuButton>
          <Text>图片镜像主机</Text>
          <Input testID="image-mirror" accessibilityLabel="图片镜像主机" placeholder="留空使用 i.pximg.net"
            autoCapitalize="none" autoCorrect={false} value={value()!.imageMirror}
            onChange={({value: host}) => { value.set({...value()!, imageMirror: host}); message.set(""); }} />
          <Button class="min-h-11 justify-center" disabled={busy()} onPress={save}><Text>保存设置</Text></Button>
          <If when={value()!.cookieAllowed}>
            <Text>{value()!.cookieSaved ? "Pixiv Cookie · 已保存" : "Pixiv Cookie · 未设置"}</Text>
            <Input masked autoComplete="off" autoCorrect={false} autoCapitalize="none"
              testID="profile-cookie" accessibilityLabel="当前账号的新 Cookie" placeholder="名称=值"
              value={cookie()} onChange={({value: next}) => cookie.set(next)} />
            <Button class="min-h-11" disabled={busy() || !cookie()} onPress={() => changeCookie(false)}><Text>保存账号 Cookie</Text></Button>
            <If when={value()!.cookieSaved}><Button class="min-h-11" disabled={busy()} onPress={() => changeCookie(true)}><Text>移除账号 Cookie</Text></Button></If>
          </If>
        </If>
        <ProxyPanel />
        <If when={busy()}><Text>正在处理…</Text></If>
        <If when={message()}><Text>{message()}</Text></If>
        <If when={!busy() && !value()}><Button class="min-h-11" onPress={load}><Text>重试</Text></Button></If>
      </Scroll>
    </NavPage>
  );
}
