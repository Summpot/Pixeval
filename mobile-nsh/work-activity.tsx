import { t } from "nsh/i18n";
import { cleanup, effect, List, signal, Text, untracked, View } from "nsh";
import { NavPage } from "nsh/base";
import { AppButton } from "./ui/button";
import { EmptyState, ErrorBanner, Skeleton } from "./ui/controls";
import { Icon } from "./ui/icon";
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
    <View class="flex-1 gap-2 bg-background p-3">
      <If when={error()}><ErrorBanner message={error()}/></If>
      <If when={busy()}><Skeleton height={56}/></If>
      <If when={!busy() && !error() && !cards().length && !next()}><EmptyState icon={props.later ? "bookmark" : "history"} title={props.later ? t("works.EmptySaved") : t("works.EmptyHistory")}/></If>
      <List testID="activity-list" each={cards()} keyExtractor={key} estimatedItemSize={82} style={{flex:1}}>
        {item => <View class="pb-2"><AppButton variant="outline" accessibilityLabel={item().title}
          class="gap-3 justify-start px-2" onPress={() => props.open({kind:item().kind, id:item().id})}>
          <View class="w-16 h-16 overflow-hidden items-center justify-center rounded-lg bg-muted">
            <If when={item().cover} else={<Icon name={item().kind === "novel" ? "book" : "image"} size={24}/>}>
              <DiscoveryCover url={item().cover!}/>
            </If>
          </View>
          <View class="flex-1 gap-1">
            <Text class="font-semibold text-card-foreground">{item().title}</Text>
            <If when={item().author}><Text class="text-sm text-muted-foreground">{item().author}</Text></If>
          </View>
          <Icon name="chevron-right" size={18}/>
        </AppButton></View>}
      </List>
      <View class="flex-row gap-2">
        <AppButton class="flex-1" variant="outline" icon="refresh" label={t("discovery.Refresh")} disabled={busy()} onPress={() => load(false)}/>
        <If when={next()}><AppButton class="flex-1" variant="tonal" icon="chevron-right" label={t("reader.NextPage")} disabled={busy()} onPress={() => load(true)}/></If>
      </View>
    </View>
  </NavPage>;
}
