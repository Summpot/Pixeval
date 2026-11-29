import { cleanup, Scroll, signal, Text, View } from "nsh";
import { Button, NavPage } from "nsh/base";
import { ArtworkImage, DownloadedArt } from "pixeval/reader";
import { type GalleryAnchor, waterfallLayout } from "./gallery-layout";
import { VirtualPages } from "./virtual-pages";

type ArtCard = Awaited<ReturnType<typeof DownloadedArt.list>>[number];

export function ArtworkGallery(props: { read: (item: ArtCard) => void }) {
  const galleries = signal<{ items: ArtCard[]; ratios: number[]; start: GalleryAnchor }[]>([]);
  const loading = signal(false);
  const error = signal("");
  let anchor: GalleryAnchor = { page: 0, fraction: 0 };
  let active = true;
  cleanup(() => { active = false; DownloadedArt.cancel(); });

  async function refresh() {
    if (loading()) return;
    loading.set(true);
    error.set("");
    try {
      const items = await DownloadedArt.list();
      if (!active) return;
      const old = galleries()[0]?.items[anchor.page];
      const page = old ? items.findIndex((item) => item.file === old.file) : -1;
      anchor = page >= 0 ? { page, fraction: anchor.fraction } :
        { page: Math.max(0, Math.min(anchor.page, items.length - 1)), fraction: 0 };
      galleries.set(items.length ? [{ items, ratios: items.map((item) => item.ratio), start: anchor }] : []);
    } catch (failure) {
      if (active) error.set(failure instanceof Error ? failure.message : String(failure));
    } finally {
      if (active) loading.set(false);
    }
  }
  void refresh();
  return (
    <NavPage title="已下载的插画">
      <View class="flex-row items-center justify-between px-3">
        <Text>{loading() ? "正在读取作品…" : `共 ${galleries()[0]?.items.length ?? 0} 件作品`}</Text>
        <Button class="min-h-11 min-w-14 items-center justify-center" disabled={loading()} onPress={refresh}><Text>刷新</Text></Button>
      </View>
      <If when={error()}><Text class="px-3">{error()}</Text></If>
      <If when={!loading() && !error() && !galleries().length}><Text class="p-3">暂无已下载的 JPEG、PNG 或 WebP 插画</Text></If>
      <Each of={galleries()}>
        {(gallery) => {
          const { items, ratios, start } = gallery();
          return <VirtualPages testID="artwork-flow" layout={(width) => waterfallLayout(ratios, width)} anchor={start}
            remember={(next) => { anchor = next; }} render={(card) => {
              const item = items[card.page];
              return (
                <View class="flex-1 gap-1 p-1" role="button" accessibilityLabel={`阅读《${item.title}》`}
                  onPress={() => props.read(item)}>
                  <ArtworkImage file={item.file} thumbnail />
                  <Text class="truncate">{item.title}</Text>
                </View>
              );
            }} />;
        }}
      </Each>
    </NavPage>
  );
}

export function ArtworkReader(props: { file: string; title: string; author: string }) {
  const width = signal(0);
  const height = signal(0);
  const fitWidth = signal(false);
  return (
    <NavPage title={props.title}>
      <View class="flex-1" onLayout={({ bounds }) => {
        width.set(bounds.size.width);
        height.set(bounds.size.height);
      }}>
        <If when={width() > 0 && height() > 0}>
          <If when={!fitWidth()}>
            <Scroll maximumZoomScale={4} centerContent class="flex-1">
              <View style={{ width: width(), height: height() }}><ArtworkImage file={props.file} /></View>
            </Scroll>
          </If>
          <If when={fitWidth()}>
            <Scroll class="flex-1" testID="artwork-long-reader">
              <ArtworkImage file={props.file} readingWidth={Math.max(1, Math.round(width()))} />
            </Scroll>
          </If>
        </If>
      </View>
      <View class="flex-row items-center justify-between px-3">
        <Text class="flex-1 truncate">{props.author}</Text>
        <Button class="min-h-11 min-w-16 items-center justify-center" onPress={() => fitWidth.set(!fitWidth())}>
          <Text>{fitWidth() ? "整图" : "适宽"}</Text>
        </Button>
      </View>
    </NavPage>
  );
}
