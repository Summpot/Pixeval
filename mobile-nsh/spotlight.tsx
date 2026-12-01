import { t } from "nsh/i18n";
import { routeLinks } from "./spotlight-links";
import { cleanup, signal, WebView, type WebViewRef } from "nsh";
import { NavPage } from "nsh/base";
import { AppButton } from "./ui/button";
import { ErrorBanner } from "./ui/controls";
import { PixivLinks } from "pixeval/reader";
import type { LinkTarget } from "./pixiv-links";

const origin = "https://www.pixivision.net";
export function Spotlight(props: {title: string; url: string; open: (target: LinkTarget) => void}) {
  const error = signal("");
  let web: WebViewRef | undefined;
  let active = true, sequence = 0;
  cleanup(() => { active = false; });
  async function link(url: string) {
    if (!/^https:\/\/(?:www\.)?pixiv\.net\//.test(url)) return;
    const version = ++sequence;
    try {
      const target = await PixivLinks.parse(url);
      if (active && version === sequence) { error.set(""); props.open(target); }
    } catch { if (active && version === sequence) error.set(t("works.InvalidArticle")); }
  }
  return <NavPage title={props.title}>
    <If when={error()}><ErrorBanner message={error()} action={<AppButton variant="outline" icon="refresh" label={t("works.ReloadArticle")}
      onPress={() => { error.set(""); web?.reload(); }}/>} /></If>
    <WebView ref={web} class="flex-1" src={props.url} allowOrigin={origin} incognito zoomable
      injectedJavaScript={routeLinks} onMessage={({data}) => void link(data)}
      onError={({message}) => { if (active) error.set(message); }} />
  </NavPage>;
}
