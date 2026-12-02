import { t } from "nsh/i18n";
import { PixelReader } from "./pixel-reader";
import { cleanup, Scroll, signal, Text, View } from "nsh";
import { NavPage } from "nsh/base";
import { AppButton } from "./ui/button";
import { OrientationActions, ReaderFrame } from "./reader-frame";
import { Icon } from "./ui/icon";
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
  bottomInset: number;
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
    <NavPage title={props.mixed ? t("shell.LocalFeed") : t("shell.Illustrations")} style={{ paddingBottom: props.bottomInset }}>
      <View class="min-h-12 flex-row items-center justify-between bg-background px-3">
        <Text>{loading() ? t("gallery.LoadingWorks") : t("gallery.Count", { count: galleries()[0]?.items.length ?? 0 })}</Text>
        <AppButton size="sm" icon="refresh" label={t("discovery.Refresh")} disabled={loading() || opening()} onPress={refresh}/>
      </View>
      <If when={error()}><Text class="px-3">{error()}</Text></If>
      <If when={opening()}><Text class="px-3">{t("links.OpeningWork")}</Text></If>
      <If when={!loading() && !error() && !galleries().length}><Text class="p-3">{props.mixed ? t("gallery.NoWorks") : t("gallery.NoPictures")}</Text></If>
      <Each of={galleries()}>
        {(gallery) => {
          const { items, ratios, start } = gallery();
          return <VirtualPages testID="artwork-flow" layout={(width) => waterfallLayout(ratios, width)} anchor={start}
            onJumpReady={(fn) => { jump = fn; }}
            remember={(next) => { anchor = next; }} render={(card) => {
              const item = items[card.page];
              return (
                <View class="flex-1 gap-1 p-1" role="button" accessibilityLabel={t("gallery.ReadTitle", { title: item.title })}
                  onPress={() => open(item, items, card.page)}>
                  <If when={item.kind === "image"}><ArtworkImage file={item.file} thumbnail /></If>
                  <If when={item.kind !== "image"}>
                    <View class="flex-1 justify-center items-center gap-1 rounded-xl bg-muted px-2">
                      <Icon name={item.kind === "animation" ? "play" : item.kind === "novel" ? "book" : "layers"} size={24}/>
                      <Text>{item.kind === "animation" ? t("gallery.Animation") : item.kind === "novel" ? t("gallery.Novel") : item.file.toLowerCase().endsWith(".zip") ? t("gallery.Zip") : t("gallery.Cbz")}</Text>
                      <Text>{item.author}</Text>
                    </View>
                  </If>
                  <Text class="truncate text-sm font-semibold text-foreground">{item.title}</Text>
                </View>
              );
            }} />;
        }}
      </Each>
    </NavPage>
  );
}

export function ArtworkReader(props: ArtworkSelection & {imageSearch: (file:string) => void; close?: () => void}) {
  const index = signal(props.start), tools = signal(true), more = signal(false);
  const current = () => props.items[index()];
  const width = signal(0), height = signal(0), fitWidth = signal(false);
  const rotation = signal(0), mirrored = signal(false);
  cleanup(() => { if (index() !== props.start) props.reveal(current().file); });

  function tap(x: number, edge: boolean) {
    if (edge && x < width()*.18 && index() > 0) index.set(index() - 1);
    else if (edge && x > width()*.82 && index()+1 < props.items.length) index.set(index()+1);
    else tools.set(!tools());
  }
  function orient(change: () => void) { change(); more.set(false); }
  return <NavPage headerVisible={false} title={current().title}>
    <View class="flex-1">
      <ReaderFrame title={current().title} author={current().author} close={props.close} tools={tools()}
        page={index()} total={props.items.length} move={index.set} prevLabel={t("gallery.PreviousItem")} nextLabel={t("gallery.NextItem")}
        thumbnail={page => <ArtworkImage file={props.items[page].file} thumbnail/>}
        resized={(w, h) => { width.set(w); height.set(h); }} more={() => more.set(true)}
        modes={[{label:fitWidth() ? t("gallery.FitImage") : t("gallery.FitWidth"), icon:"expand", choose:() => fitWidth.set(!fitWidth())}]}
        share={<Each of={[current().file]}>{file => <ShareFile image label={t("gallery.ShareOriginal")}
          title={current().title} file={() => DownloadedArt.shareFile(file())}/>}</Each>}>
        <If when={width() > 0 && height() > 0}>
          <Each of={[current().file]}>{file =>
            <View class="flex-1">
              <If when={!fitWidth()}>
                <PixelReader width={width()} height={height()} file={() => DownloadedArt.shareFile(file())}
                  rotation={rotation()} mirrored={mirrored()} tap={tap}>
                  <ArtworkImage file={file()}/>
                </PixelReader>
              </If>
              <If when={fitWidth()}>
                <Scroll class="flex-1" testID="artwork-long-reader">
                  <View accessibilityLabel={t("gallery.Canvas")} style={{minHeight:height()}}
                    onPress={event => tap(event.position.x, event.clickCount > 0)}>
                    <ArtworkImage file={file()} readingWidth={Math.max(1, Math.round(width()))}/>
                  </View>
                </Scroll>
              </If>
            </View>
          }</Each>
        </If>
      </ReaderFrame>
      <ReaderPlayback open={more()} onOpenChange={more.set} position={index} count={props.items.length} move={index.set}
        scope={t("gallery.CurrentList")}>
        <If when={!fitWidth()}><OrientationActions mirrored={mirrored()}
          rotate={() => orient(() => rotation.set((rotation()+1)%4))}
          mirror={() => orient(() => mirrored.set(!mirrored()))}
          reset={() => orient(() => { rotation.set(0); mirrored.set(false); })}/></If>
        <AppButton icon="search" label={t("shell.ImageSearch")}
          onPress={() => { more.set(false); props.imageSearch(current().file); }}/>
      </ReaderPlayback>
    </View>
  </NavPage>;
}
