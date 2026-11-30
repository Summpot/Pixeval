import { t } from "nsh/i18n";
import { cleanup, effect, List, signal, Text, untracked, View } from "nsh";
import { Button, NavPage } from "nsh/base";
import { DiscoveryCover, WorkActivity } from "pixeval/reader";
import { type LinkTarget } from "./pixiv-links";

type Card = Awaited<ReturnType<typeof WorkActivity.page>>["items"][number];

export function ActivityList(props: { later: boolean; visible: boolean; open: (target: LinkTarget) => void }) {
  const cards = signal<Card[]>([]), next = signal<string | null>(null), busy = signal(false), error = signal("");
  const key = (item: Card) => item.kind + ":" + item.id;
  let active = true, generation = 0;
  cleanup(() => { active = false; });
  async function load(more: boolean) {
    if (more && busy()) return;
    const version = ++generation;
    const cursor = more ? next() : null;
    busy.set(true); error.set("");
    try {
      const result = await WorkActivity.page(props.later, cursor);
      if (!active || generation !== version) return;
      const prior = more ? cards() : [], seen = new Set(prior.map(key));
      cards.set([...prior, ...result.items.filter(item => !seen.has(key(item)))]);
      next.set(result.next ?? null);
    } catch (e) { if (active && generation === version) error.set(e instanceof Error ? e.message : String(e)); }
    finally { if (active && generation === version) busy.set(false); }
  }
  effect(() => { if (props.visible) untracked(() => { void load(false); }); });
  return <NavPage title={props.later ? t("navigation.WatchLater") : t("navigation.BrowsingHistory")}>
    <View class="flex-1 gap-2 p-3">
      <If when={error()}><Text>{error()}</Text></If>
      <If when={busy()}><Text>{t("links.Loading")}</Text></If>
      <If when={!busy() && !error() && !cards().length && !next()}><Text>{props.later ? t("works.EmptySaved") : t("works.EmptyHistory")}</Text></If>
      <List each={cards()} keyExtractor={key} estimatedItemSize={80} style={{ flex: 1 }}>
        {item => <Button class="min-h-20 flex-row gap-2 items-center" onPress={() => props.open({ kind: item().kind, id: item().id })}>
          <If when={item().cover}><View class="w-16 h-16"><DiscoveryCover url={item().cover!} /></View></If>
          <View class="flex-1"><Text class="font-semibold">{item().title}</Text><Text>{item().author}</Text></View>
        </Button>}
      </List>
      <View class="flex-row gap-2">
        <Button class="min-h-11 flex-1 justify-center" disabled={busy()} onPress={() => load(false)}><Text>{t("discovery.Refresh")}</Text></Button>
        <If when={next()}><Button class="min-h-11 flex-1 justify-center" disabled={busy()} onPress={() => load(true)}><Text>{t("reader.NextPage")}</Text></Button></If>
      </View>
    </View>
  </NavPage>;
}
