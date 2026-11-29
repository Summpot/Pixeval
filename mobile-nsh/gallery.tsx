import { cleanup, computed, List, type ListRef, Scroll, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { ComicPage, Manga } from "pixeval/reader";
import { anchorAt, columnCount, type GalleryAnchor, visibleCards, waterfallLayout } from "./gallery-layout";

function Thumbnail(props: { page: number; open: (page: number) => void }) {
  return (
    <View role="button" accessibilityLabel={`阅读第 ${props.page + 1} 页`}
      onPress={() => props.open(props.page)} style={{ flex: 1, padding: 6, gap: 4 }}>
      <ComicPage page={props.page} thumbnail />
      <Text style={{ textAlign: "center" }}>{`第 ${props.page + 1} 页`}</Text>
    </View>
  );
}

function Waterfall(props: {
  ratios: number[];
  anchor: GalleryAnchor;
  remember: (anchor: GalleryAnchor) => void;
  open: (page: number) => void;
}) {
  const height = signal(1);
  let anchor = props.anchor;
  let lastWidth = 0;
  function place(width: number, viewport: number) {
    const layout = waterfallLayout(props.ratios, width);
    const card = layout.cards[anchor.page];
    const start = Math.max(0, Math.min(layout.height - viewport, card.y + card.height * anchor.fraction));
    return { layout, start };
  }
  const positioned = signal<ReturnType<typeof place>[]>([]);
  return (
    <View class="flex-1" onLayout={({ bounds }) => {
      const { width, height: viewport } = bounds.size;
      if (width <= 0 || viewport <= 0) return;
      height.set(viewport);
      if (width !== lastWidth) {
        lastWidth = width;
        positioned.set([place(width, viewport)]);
      }
    }}>
      <Each of={positioned()}>
        {(position) => {
          const { layout, start } = position();
          const top = signal(start);
          const cards = computed(() => visibleCards(layout, top() - height() / 2, top() + height() * 1.5));
          function remember(y: number) {
            top.set(y);
            anchor = anchorAt(layout, y);
            props.remember(anchor);
          }
          return (
            <Scroll testID="waterfall" class="flex-1" contentOffset={{ y: start }}
              onScroll={({ offset }) => remember(offset.y)}>
              <View style={{ height: layout.height }}>
                <Each of={cards()} key={(card) => card.page}>
                  {(card) => (
                    <View style={{ position: "absolute", top: card().y, left: card().x, width: card().width, height: card().height }}>
                      <Thumbnail page={card().page} open={props.open} />
                    </View>
                  )}
                </Each>
              </View>
            </Scroll>
          );
        }}
      </Each>
    </View>
  );
}

export function ComicGallery(props: { pages: number; open: (page: number) => void }) {
  const items = Array.from({ length: props.pages }, (_, i) => i);
  const columns = signal(2);
  const waterfall = signal(false);
  const loading = signal(false);
  const error = signal("");
  let ratios: number[] = [];
  let grid!: ListRef;
  let anchor = { page: 0, fraction: 0 };
  let active = true;
  cleanup(() => { active = false; });

  async function switchLayout() {
    if (loading()) return;
    if (waterfall()) {
      waterfall.set(false);
      return;
    }
    loading.set(true);
    error.set("");
    try {
      if (!ratios.length) ratios = await Manga.pageRatios();
      if (!active) return;
      const at = await grid.measureScrollPosition();
      if (!active) return;
      if (at) anchor = { page: at.index, fraction: Math.max(0, Math.min(1, at.offset / 178)) };
      waterfall.set(true);
    } catch (failure) {
      if (active) error.set(failure instanceof Error ? failure.message : String(failure));
    } finally {
      if (active) loading.set(false);
    }
  }
  return (
    <View class="flex-1" onLayout={({ bounds }) => columns.set(columnCount(bounds.size.width))}>
      <Button class="min-h-11 justify-center px-3" disabled={loading()} onPress={switchLayout}>
        <Text>{loading() ? "正在读取页面尺寸…" : waterfall() ? "切换到网格" : "切换到瀑布流"}</Text>
      </Button>
      <If when={error()}><Text>{error()}</Text></If>
      <If when={!waterfall()}>
        <List ref={grid} each={items} numColumns={columns()} estimatedItemSize={178} initialScrollIndex={anchor.page} style={{ flex: 1 }}>
          {(page) => <View style={{ height: 178 }}><Thumbnail page={page()} open={props.open} /></View>}
        </List>
      </If>
      <If when={waterfall()}>
        <Waterfall ratios={ratios} anchor={anchor} remember={(next) => { anchor = next; }} open={props.open} />
      </If>
    </View>
  );
}
