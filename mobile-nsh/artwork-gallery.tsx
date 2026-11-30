import { PixelReader } from "./pixel-reader";
import { cleanup, Scroll, signal, Text, View } from "nsh";
import { Button, NavPage } from "nsh/base";
import { ArtworkImage, Bookshelf, DownloadedArt } from "pixeval/reader";
import { type GalleryAnchor, waterfallLayout } from "./gallery-layout";
import { VirtualPages } from "./virtual-pages";
import { ShareFile } from "./share-file";
import { ReaderPlayback } from "./reader-playback";

type ArtCard = Awaited<ReturnType<typeof DownloadedArt.list>>[number];

export interface ArtworkSelection {
  items: ArtCard[];
  start: number;
  reveal: (file: string) => void;
}

export function ArtworkGallery(props: {
  mixed: boolean;
  read: (selection: ArtworkSelection) => void;
  readBook: (book: NonNullable<Awaited<ReturnType<typeof Bookshelf.open>>>, novel: boolean) => void;
  play: (animation: NonNullable<Awaited<ReturnType<typeof DownloadedArt.openAnimation>>>) => void;
}) {
  const galleries = signal<{ items: ArtCard[]; ratios: number[]; start: GalleryAnchor }[]>([]);
  const loading = signal(false);
  const opening = signal(false);
  const error = signal("");
  let anchor: GalleryAnchor = { page: 0, fraction: 0 };
  let jump: ((page: number) => void) | undefined;
  let active = true;
  cleanup(() => { active = false; DownloadedArt.cancel(); if (props.mixed) Bookshelf.cancel(); });

  function reveal(file: string) {
    const page = galleries()[0]?.items.findIndex((item) => item.file === file) ?? -1;
    if (active && page >= 0) jump?.(page);
  }

  async function refresh() {
    if (loading()) return;
    loading.set(true);
    error.set("");
    try {
      const items = await DownloadedArt.list(props.mixed);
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
  async function open(item: ArtCard, items: ArtCard[], page: number) {
    if (opening() || loading()) return;
    if (item.kind === "image") {
      const images = props.mixed ? items.filter(card => card.kind === "image") : items;
      props.read({ items: images, start: props.mixed ? images.indexOf(item) : page, reveal });
      return;
    }
    opening.set(true);
    error.set("");
    try {
      if (item.kind === "animation") {
        const animation = await DownloadedArt.openAnimation(item.id);
        if (active && animation) props.play(animation);
      } else {
        const book = await Bookshelf.open(item.id);
        if (active && book) props.readBook(book, item.kind === "novel");
      }
    } catch (failure) {
      if (active) error.set(failure instanceof Error ? failure.message : String(failure));
    } finally {
      if (active) opening.set(false);
    }
  }
  void refresh();
  return (
    <NavPage title={props.mixed ? "本地作品流" : "已下载的插画"}>
      <View class="flex-row items-center justify-between px-3">
        <Text>{loading() ? "正在读取作品…" : `共 ${galleries()[0]?.items.length ?? 0} 件作品`}</Text>
        <Button class="min-h-11 min-w-14 items-center justify-center" disabled={loading() || opening()} onPress={refresh}><Text>刷新</Text></Button>
      </View>
      <If when={error()}><Text class="px-3">{error()}</Text></If>
      <If when={opening()}><Text class="px-3">正在打开作品…</Text></If>
      <If when={!loading() && !error() && !galleries().length}><Text class="p-3">{props.mixed ? "暂无可阅读的本地成品" : "暂无已下载的 JPEG、PNG 或 WebP 插画"}</Text></If>
      <Each of={galleries()}>
        {(gallery) => {
          const { items, ratios, start } = gallery();
          return <VirtualPages testID="artwork-flow" layout={(width) => waterfallLayout(ratios, width)} anchor={start}
            onJumpReady={(fn) => { jump = fn; }}
            remember={(next) => { anchor = next; }} render={(card) => {
              const item = items[card.page];
              return (
                <View class="flex-1 gap-1 p-1" role="button" accessibilityLabel={`阅读《${item.title}》`}
                  onPress={() => open(item, items, card.page)}>
                  <If when={item.kind === "image"}><ArtworkImage file={item.file} thumbnail /></If>
                  <If when={item.kind !== "image"}>
                    <View class="flex-1 justify-center px-2">
                      <Text>{item.kind === "animation" ? "Ugoira 动图" : item.kind === "novel" ? "EPUB 小说" : item.file.toLowerCase().endsWith(".zip") ? "ZIP 漫画" : "CBZ 漫画"}</Text>
                      <Text>{item.author}</Text>
                    </View>
                  </If>
                  <Text class="truncate">{item.title}</Text>
                </View>
              );
            }} />;
        }}
      </Each>
    </NavPage>
  );
}

export function ArtworkReader(props: ArtworkSelection & {imageSearch:(file:string)=>void}) {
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
                  <PixelReader width={width()} height={height()} file={()=>DownloadedArt.shareFile(file())}>
                    <ArtworkImage file={file()} />
                  </PixelReader>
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
        <Button class="min-h-11" onPress={()=>props.imageSearch(current().file)}><Text>以图搜图</Text></Button>
        <Button class="min-h-11 min-w-16 items-center justify-center" onPress={() => fitWidth.set(!fitWidth())}>
          <Text>{fitWidth() ? "整图" : "适宽"}</Text>
        </Button>
      </View>
      <View class="px-3">
        <Each of={[current().file]}>
          {(file) => <ShareFile image label="分享原图" title={current().title} file={() => DownloadedArt.shareFile(file())} />}
        </Each>
      </View>
      <If when={props.items.length > 1}>
        <ReaderPlayback position={index} count={props.items.length} move={to=>index.set(to)} scope="当前列表的插画" />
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
