import { t } from "nsh/i18n";
import { cleanup, List, type ListRef, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { ComicPage, Manga } from "pixeval/reader";
import { columnCount, waterfallLayout } from "./gallery-layout";

import { VirtualPages } from "./virtual-pages";

function Thumbnail(props: { page: number; open: (page: number) => void }) {
  return (
    <View role="button" accessibilityLabel={t("gallery.ReadPage", { page: props.page + 1 })}
      onPress={() => props.open(props.page)} style={{ flex: 1, padding: 6, gap: 4 }}>
      <ComicPage page={props.page} thumbnail />
      <Text style={{ textAlign: "center" }}>{t("reader.Page", { page: props.page + 1 })}</Text>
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
        <Text>{loading() ? t("gallery.LoadingSizes") : waterfall() ? t("gallery.Grid") : t("gallery.Waterfall")}</Text>
      </Button>
      <If when={error()}><Text>{error()}</Text></If>
      <If when={!waterfall()}>
        <List ref={grid} each={items} numColumns={columns()} estimatedItemSize={178} initialScrollIndex={anchor.page} style={{ flex: 1 }}>
          {(page) => <View style={{ height: 178 }}><Thumbnail page={page()} open={props.open} /></View>}
        </List>
      </If>
      <If when={waterfall()}>
        <VirtualPages testID="waterfall" layout={(width) => waterfallLayout(ratios, width)} anchor={anchor}
          remember={(next) => { anchor = next; }} render={(card) => <Thumbnail page={card.page} open={props.open} />} />
      </If>
    </View>
  );
}
