import { t } from "nsh/i18n";
import { computed, signal, Text, View } from "nsh";
import { MenuButton } from "nsh/base";
import { Discovery, DiscoveryCover } from "pixeval/reader";
import { waterfallLayout } from "./gallery-layout";
import { VirtualPages } from "./virtual-pages";
import { densities, layouts, orderings, sortLoaded } from "./work-layout";

type Card = Awaited<ReturnType<typeof Discovery.next>>["items"][number];
const key = (card: Card) => card.kind + ":" + card.id;

export function WorkGrid(props: {
  items: Card[]; press: (card: Card, ordered: Card[]) => void; multi: boolean; selected: string[];
}) {
  const mode = signal<keyof typeof layouts>("grid");
  const density = signal<keyof typeof densities>("normal");
  const order = signal<keyof typeof orderings>("feed");
  const sortable = () => props.items.some(card => card.kind === "artwork" || card.kind === "novel");
  let anchor = { key: "", page: 0, fraction: 0 };
  const gallery = computed(() => {
    const items = sortLoaded(props.items, order());
    const minimum = densities[density()].minimum;
    const grid = mode() === "grid";
    const ratios = items.map(item => grid ? 1 : item.ratio);
    return items.length ? [{ items, minimum, ratios }] : [];
  });
  return <View class="flex-1">
    <If when={!props.multi}><View class="flex-row items-center gap-2">
      <MenuButton class="min-h-11 flex-1 justify-center" accessibilityLabel={`${t("grid.Layout")} · ${t(layouts[mode()])}`}
        items={Object.entries(layouts).map(([id,label]) => ({ id,label:t(label),checked:id === mode() }))}
        onSelect={({id}) => { if (id === "grid" || id === "waterfall") mode.set(id); }}><Text>{t(layouts[mode()])}</Text></MenuButton>
      <MenuButton class="min-h-11 flex-1 justify-center" accessibilityLabel={`${t("grid.Density")} · ${t(densities[density()].label)}`}
        items={Object.entries(densities).map(([id,v]) => ({ id,label:t(v.label),checked:id === density() }))}
        onSelect={({id}) => { if (id === "compact" || id === "normal" || id === "large") density.set(id); }}><Text>{t(densities[density()].label)}</Text></MenuButton>
      <If when={sortable()}><MenuButton class="min-h-11 flex-1 justify-center" accessibilityLabel={`${t("grid.Order")} · ${t(orderings[order()])}`}
        items={Object.entries(orderings).map(([id,label]) => ({ id,label:t(label),checked:id === order() }))}
        onSelect={({id}) => { if (id === "feed" || id === "popularity" || id === "newest" || id === "oldest") order.set(id); }}>
        <Text>{t(orderings[order()])}</Text></MenuButton></If>
    </View></If>
    <Each of={gallery()}>{group => {
      const {items, ratios, minimum} = group();
      const found = items.findIndex(item => key(item) === anchor.key);
      const start = { page: found >= 0 ? found : Math.min(anchor.page, items.length - 1), fraction: found >= 0 ? anchor.fraction : 0 };
      return <VirtualPages testID="online-work-grid" anchor={start} layout={width => waterfallLayout(ratios, width, minimum)}
        remember={next => { anchor = { ...next, key: key(items[next.page]) }; }}
        render={position => {
          const card = items[position.page];
          const selected = () => props.multi && props.selected.includes(key(card));
          return <View class="flex-1 p-1" role="button" accessibilityLabel={card.title} accessibilityState={{selected:selected()}}
            onPress={() => props.press(card, items)}>
            <View class="flex-1"><If when={card.cover}><DiscoveryCover url={card.cover!} /></If></View>
            <Text class="truncate font-semibold">{(selected() ? "☑ " : "") + card.title}</Text>
            <Text class="truncate">{card.author}</Text>
          </View>;
        }} />;
    }}</Each>
  </View>;
}
