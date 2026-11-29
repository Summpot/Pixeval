import { cleanup, Scroll, signal, Text, View } from "nsh";
import process from "process";
import { Button, NavPage } from "nsh/base";
import { ArtworkImage, DownloadedArt } from "pixeval/reader";
import { type GalleryAnchor, waterfallLayout } from "./gallery-layout";
import { VirtualPages } from "./virtual-pages";
import { ShareFile } from "./share-file";

type ArtCard = Awaited<ReturnType<typeof DownloadedArt.list>>[number];

export interface ArtworkSelection {
  items: ArtCard[];
  start: number;
  reveal: (file: string) => void;
}

export function ArtworkGallery(props: { read: (selection: ArtworkSelection) => void }) {
  const galleries = signal<{ items: ArtCard[]; ratios: number[]; start: GalleryAnchor }[]>([]);
  const loading = signal(false);
  const error = signal("");
  let anchor: GalleryAnchor = { page: 0, fraction: 0 };
  let jump: ((page: number) => void) | undefined;
  let active = true;
  cleanup(() => { active = false; DownloadedArt.cancel(); });

  function reveal(file: string) {
    const page = galleries()[0]?.items.findIndex((item) => item.file === file) ?? -1;
    if (active && page >= 0) jump?.(page);
  }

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
            onJumpReady={(fn) => { jump = fn; }}
            remember={(next) => { anchor = next; }} render={(card) => {
              const item = items[card.page];
              return (
                <View class="flex-1 gap-1 p-1" role="button" accessibilityLabel={`阅读《${item.title}》`}
                  onPress={() => props.read({ items, start: card.page, reveal })}>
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

export function ArtworkReader(props: ArtworkSelection) {
  const index = signal(props.start);
  const current = () => props.items[index()];
  const width = signal(0);
  const height = signal(0);
  const fitWidth = signal(false);
  cleanup(() => {
    if (index() !== props.start) props.reveal(current().file);
  });
  return (
    <NavPage title={current().title}>
      <View class="flex-1" onLayout={({ bounds }) => {
        width.set(bounds.size.width);
        height.set(bounds.size.height);
      }}>
        <If when={width() > 0 && height() > 0}>
          <Each of={[current().file]}>
            {(file) => (
              <View class="flex-1">
                <If when={!fitWidth()}>
                  <Scroll maximumZoomScale={4} centerContent class="flex-1">
                    <View style={{ width: width(), height: height() }}><ArtworkImage file={file()} /></View>
                  </Scroll>
                </If>
                <If when={fitWidth()}>
                  <Scroll class="flex-1" testID="artwork-long-reader">
                    <ArtworkImage file={file()} readingWidth={Math.max(1, Math.round(width()))} />
                  </Scroll>
                </If>
              </View>
            )}
          </Each>
        </If>
      </View>
      <View class="flex-row items-center justify-between px-3">
        <Text class="flex-1 truncate">{current().author}</Text>
        <Each of={[current().file]}>
          {(file) => <ShareFile label="分享原图" title={current().title} file={() => `${process.dataDir}/downloads/${file()}`} />}
        </Each>
        <Button class="min-h-11 min-w-16 items-center justify-center" onPress={() => fitWidth.set(!fitWidth())}>
          <Text>{fitWidth() ? "整图" : "适宽"}</Text>
        </Button>
      </View>
      <If when={props.items.length > 1}>
        <View class="flex-row items-center justify-between px-3">
          <Button class="min-h-11 justify-center" disabled={index() === 0}
            onPress={() => index.set(Math.max(0, index() - 1))}><Text>上一件作品</Text></Button>
          <Text>{`${index() + 1} / ${props.items.length}`}</Text>
          <Button class="min-h-11 justify-center" disabled={index() + 1 === props.items.length}
            onPress={() => index.set(Math.min(props.items.length - 1, index() + 1))}><Text>下一件作品</Text></Button>
        </View>
      </If>
    </NavPage>
  );
}
