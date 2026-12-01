import { computed, Scroll, signal, Text, token, View } from "nsh";
import { MenuButton } from "nsh/base";
import { t } from "nsh/i18n";
import { Discovery, DiscoveryCover } from "pixeval/reader";
import { selectable, workKey } from "./bulk-operation";
import { waterfallLayout } from "./gallery-layout";
import { Icon } from "./ui/icon";
import { VirtualPages } from "./virtual-pages";
import { densities, layouts, orderings, sortLoaded } from "./work-layout";

type Card = Awaited<ReturnType<typeof Discovery.next>>["items"][number];

export function createGridPreferences() {
  return {
    layout: signal<keyof typeof layouts>("grid"),
    density: signal<keyof typeof densities>("normal"),
    order: signal<keyof typeof orderings>("feed"),
  };
}

type Preferences = ReturnType<typeof createGridPreferences>;

export function GridMenuChip(props: {
  label: string; value: string; items: {id: string; label: string; checked?: boolean}[];
  onSelect: (id: string) => void; testID?: string; accessibilityLabel?: string;
}) {
  return <MenuButton testID={props.testID}
    class="min-h-[46px] min-w-[46px] shrink-0 flex-row items-center justify-center gap-1 rounded-full border border-input bg-card px-3"
    accessibilityLabel={props.accessibilityLabel ?? [props.label, props.value].join(" · ")}
    items={props.items} onSelect={({id}) => props.onSelect(id)}>
    <Text class="text-sm font-medium text-card-foreground">{props.value}</Text>
    <Icon name="chevron-down" size={14} color={token("muted-foreground")}/>
  </MenuButton>;
}

export function WorkGridOptions(props: { preferences: Preferences; sortable: boolean }) {
  const {layout, density, order} = props.preferences;
  return <>
    <GridMenuChip testID="work-layout" label={t("grid.Layout")} value={t(layouts[layout()])}
      items={Object.entries(layouts).map(([id, label]) => ({id, label:t(label), checked:id === layout()}))}
      onSelect={id => { if (id === "grid" || id === "waterfall") layout.set(id); }}/>
    <GridMenuChip testID="work-density" label={t("grid.Density")} value={t(densities[density()].label)}
      items={Object.entries(densities).map(([id, value]) => ({id, label:t(value.label), checked:id === density()}))}
      onSelect={id => { if (id === "compact" || id === "normal" || id === "large") density.set(id); }}/>
    <If when={props.sortable}>
      <GridMenuChip testID="work-order" label={t("grid.Order")} value={t(orderings[order()])}
        items={Object.entries(orderings).map(([id, label]) => ({id, label:t(label), checked:id === order()}))}
        onSelect={id => { if (id === "feed" || id === "popularity" || id === "newest" || id === "oldest") order.set(id); }}/>
    </If>
  </>;
}

function WorkTile(props: { card: Card; compact: boolean; multi: boolean; selected: boolean; press: () => void }) {
  const card = props.card;
  const suffix = card.kind + "-" + card.id;
  const pages = card.pageCount ?? 0;
  const badges = [
    pages > 1 ? pages + "P" : "", card.animated ? "GIF" : "",
    card.isAi ? "AI" : "", card.isR18 ? "R18" : "",
  ].filter(Boolean).join(" · ");
  const work = selectable(card);
  return <View class="flex-1 p-1">
    <View role="button" testID={"work-card-" + suffix} accessibilityLabel={card.title}
      accessibilityDescription={[card.author, badges, work ? t("detailUi.Bookmarks", {count:card.bookmarks}) : "",
        card.bookmarked ? t("grid.Bookmarked") : ""].filter(Boolean).join(" · ")}
      accessibilityState={{selected:props.selected}} onPress={props.press}
      class={"flex-1 rounded-xl overflow-hidden bg-card " + (props.selected ? "border-2 border-primary" : "border border-border")}>
      <View class="flex-1 items-center justify-center overflow-hidden bg-muted" testID={"work-cover-" + suffix}>
        <Icon name={card.kind === "user" ? "user" : card.kind === "novel" ? "book" : "image"}
          size={28} color={token("muted-foreground")}/>
        <If when={card.cover}>
          <View class="absolute inset-0"><DiscoveryCover url={card.cover!} quiet/></View>
        </If>
        <If when={props.multi && work} else={
          <If when={badges}><View testID={"work-badges-" + suffix} class="absolute top-1 right-1 rounded-full px-2 py-1"
            style={{backgroundColor:"rgba(12,20,30,0.82)"}}>
            <Text class="text-xs font-semibold text-white">{badges}</Text>
          </View></If>
        }>
          <View testID={"work-choice-" + suffix} class={"absolute top-1 right-1 h-6 w-6 items-center justify-center rounded-full border-2 " +
            (props.selected ? "bg-primary border-primary" : "bg-card border-input")}>
            <If when={props.selected}><Icon name="check" size={16} color={token("primary-foreground")}/></If>
          </View>
        </If>
      </View>
      <If when={!props.compact}>
        <View testID={"work-caption-" + suffix} class="justify-center gap-1 px-2" style={{height:49}}>
          <Text class="truncate text-sm font-semibold text-card-foreground">{card.title}</Text>
          <View class="flex-row items-center gap-1">
            <Text class="flex-1 truncate text-xs text-muted-foreground">{card.author}</Text>
            <If when={work}>
              <Icon name={card.bookmarked ? "check-circle" : "heart"} size={14}
                color={token(card.bookmarked ? "primary" : "muted-foreground")}/>
              <Text class="text-xs font-medium text-card-foreground">{card.bookmarks}</Text>
            </If>
          </View>
        </View>
      </If>
    </View>
  </View>;
}

export function WorkGrid(props: {
  items: Card[]; press: (card: Card, ordered: Card[]) => void; multi: boolean; selected: string[];
  preferences?: Preferences; onEndReached?: () => void; onRefresh?: () => void; refreshing?: boolean;
}) {
  const preferences = props.preferences ?? createGridPreferences();
  let anchor = { key: "", page: 0, fraction: 0 };
  const gallery = computed(() => {
    const items = sortLoaded(props.items, preferences.order());
    const density = preferences.density();
    const grid = preferences.layout() === "grid";
    const ratios = items.map(item => grid ? 1 : item.ratio);
    return items.length ? [{items, density, ratios}] : [];
  });
  return <View class="flex-1">
    <If when={!props.preferences && !props.multi}>
      <Scroll horizontal style={{height:44, flexGrow:0}} contentStyle={{flexDirection:"row", gap:8}}>
        <WorkGridOptions preferences={preferences} sortable={props.items.some(selectable)}/>
      </Scroll>
    </If>
    <Each of={gallery()}>{group => {
      const {items, ratios, density} = group();
      const found = items.findIndex(item => workKey(item) === anchor.key);
      const start = {page: found >= 0 ? found : Math.min(anchor.page, items.length - 1), fraction: found >= 0 ? anchor.fraction : 0};
      const compact = density === "compact";
      return <VirtualPages testID="online-work-grid" anchor={start}
        layout={width => waterfallLayout(ratios, width, densities[density].minimum, compact ? 10 : 59)}
        onEndReached={props.onEndReached} refreshing={props.refreshing} onRefresh={props.onRefresh}
        remember={next => { anchor = {...next, key:workKey(items[next.page])}; }}
        render={position => {
          const card = items[position.page];
          return <WorkTile card={card} compact={compact} multi={props.multi}
            selected={props.multi && props.selected.includes(workKey(card))} press={() => props.press(card, items)}/>;
        }}/>;
    }}</Each>
  </View>;
}
