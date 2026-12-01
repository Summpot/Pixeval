import { t } from "nsh/i18n";
import { cleanup, Scroll, signal, type Signal, Text, View } from "nsh";
import { NavPage } from "nsh/base";
import { AppButton } from "./ui/button";
import { OrientationActions, ReaderFrame } from "./reader-frame";
import { ComicPage, Manga, OnlineArt } from "pixeval/reader";
import { adjacentWorks, type ReaderFlow } from "./reader-flow";
import { continuousLayout, type GalleryAnchor } from "./gallery-layout";
import { VirtualPages } from "./virtual-pages";
import { ShareFile } from "./share-file";
import { PixelReader } from "./pixel-reader";
import { ReaderPlayback } from "./reader-playback";

export type PagedWork = {id: string; title: string; pages: number};
type WorkChoice = {id: string; title: string};
type WorkControls = {previous?: WorkChoice; next?: WorkChoice; busy: () => boolean;
  error: () => string; choose: (work: WorkChoice) => void};

export function OnlinePageReader(props: {book: PagedWork; start: number; flow: ReaderFlow;
  close?: () => void; open: typeof OnlineArt.openPages; changed: (work: PagedWork) => void}) {
  const current = signal({book:props.book, start:props.start});
  const tools = signal(true);
  const busy = signal(false), error = signal("");
  let active = true;
  cleanup(() => { active = false; if (busy()) OnlineArt.cancel(); });
  async function choose(target: WorkChoice) {
    if (busy()) return;
    busy.set(true); error.set("");
    try {
      const next = await props.open(props.flow.uid, target.id);
      if (active && next) {
        const book = {id:target.id, title:next.title, pages:next.pages};
        current.set({book, start:0});
        props.changed(book);
      }
    } catch (reason) {
      if (active) error.set(String(reason));
    } finally { if (active) busy.set(false); }
  }
  return <NavPage title={current().book.title} headerVisible={false}><Each of={[current()]} key={item => item.book.id}>{item => {
    const controls = {...adjacentWorks(props.flow, item().book.id), busy, error, choose};
    return <ReadingPages title={item().book.title} pages={item().book.pages} start={item().start} online tools={tools} close={props.close} workControls={controls}/>;
  }}</Each></NavPage>;
}

type PageProps = { title: string; pages: number; start: number; online?: boolean; close?: () => void };
export function Reader(props: PageProps) {
  const tools = signal(true);
  return <NavPage title={props.title} headerVisible={false}><ReadingPages {...props} tools={tools}/></NavPage>;
}

function ReadingPages(props: PageProps & {tools: Signal<boolean>; workControls?: WorkControls}) {
  const original = signal(false), more = signal(false);
  const rotation = signal(0), mirrored = signal(false), tools = props.tools;

  const page = signal(props.start);
  const fitWidth = signal(false);
  const continuous = signal(false);
  const loading = signal(false);
  const error = signal("");
  const width = signal(1);
  const height = signal(1);
  let ratios: number[] = [];
  let anchor: GalleryAnchor = { page: props.start, fraction: 0 };
  let jump: ((page: number) => void) | undefined;
  let active = true;
  cleanup(() => { active = false; });

  function remember(next: GalleryAnchor) {
    anchor = next;
    page.set(next.page);
  }
  function move(to: number) {
    if (continuous()) jump?.(to);

    remember({ page: to, fraction: 0 });
  }
  function tapPage(x:number, pointer:boolean) {
    if(pointer && width()>0) {
      if(x<width()*.18 && page()>0){move(page()-1);return;}
      if(x>width()*.82 && page()+1<props.pages){move(page()+1);return;}
    }
    tools.set(!tools());
  }
  async function switchMode() {
    if (loading()) return;
    if (continuous()) {
      jump = undefined;
      continuous.set(false);
      return;
    }
    loading.set(true);
    error.set("");
    try {
      if (!ratios.length) ratios = await Manga.pageRatios();
      if (active) continuous.set(true);
    } catch (failure) {
      if (active) error.set(failure instanceof Error ? failure.message : String(failure));
    } finally {
      if (active) loading.set(false);
    }
  }
  function applyOrientation(change: () => void) { change(); more.set(false); }
  return <View class="flex-1 bg-black">
    <ReaderFrame title={props.title} close={props.close} tools={tools()} page={page()} total={props.pages}
      prevLabel={t("reader.PrevPage")} nextLabel={t("reader.NextPage")} move={move}
      resized={(w, h) => { width.set(w); height.set(h); }} error={error()} more={() => more.set(true)}
      modes={[
        ...(!continuous() ? [{label: fitWidth() ? t("gallery.FitPage") : t("gallery.FitWidth"), icon:"expand" as const,
          choose: () => { anchor = {page:page(), fraction:0}; fitWidth.set(!fitWidth()); }}] : []),
        ...(props.pages > 1 ? [{label: loading() ? t("gallery.LoadingSizes") : continuous() ? t("gallery.Paged") : t("gallery.Continuous"),
          icon:"layers" as const, choose:switchMode, disabled:loading()}] : []),
      ]}
      share={<ShareFile image label={t("gallery.SharePage")} title={props.title + " · " + t("reader.Page", {page:page()+1})}
        file={() => Manga.shareFile(page())}/>}>
        <If when={continuous()}>
          <VirtualPages testID="continuous-reader" alignLastPage
            layout={(w) => continuousLayout(ratios, w)} anchor={anchor} remember={remember}
            onJumpReady={(fn) => { jump = fn; }}
            render={card => <View class="flex-1" accessibilityLabel={t("gallery.Canvas")}
              onPress={() => tools.set(!tools())}><ComicPage page={card.page} original={original()}
                readingWidth={Math.max(1, Math.round(card.width))}/></View>} />
        </If>
        <If when={!continuous()}>
          <Each of={[page()]}>
            {(current) => {
              const startFraction = anchor.page === current() ? anchor.fraction : 0;
              const scaledHeight = () => Math.round(width()) * (ratios[current()] ?? 0);
              return (
                <View class="flex-1">
                  <If when={!fitWidth()}>
                    <PixelReader width={width()} height={height()} rotation={rotation()} mirrored={mirrored()}
                      file={()=>Manga.shareFile(current())} tap={tapPage}>
                      <ComicPage page={current()} original={original()} />
                    </PixelReader>
                  </If>
                  <If when={fitWidth()}>
                    <Scroll testID="long-reader" class="flex-1" contentOffset={{ y: scaledHeight() * startFraction }}
                      onScroll={({ offset, contentSize }) => {
                        if (!continuous() && current() === page() && contentSize.height > 0)
                          anchor = { page: current(), fraction: Math.max(0, Math.min(1, offset.y / contentSize.height)) };
                      }}>
                      <View style={{ minHeight: scaledHeight() }} accessibilityLabel={t("gallery.Canvas")}
                        onPress={event=>tapPage(event.position.x,event.clickCount>0)}>
                        <ComicPage page={current()} original={original()} readingWidth={Math.max(1, Math.round(width()))} />
                      </View>
                    </Scroll>
                  </If>
                </View>
              );
            }}
          </Each>
        </If>
    </ReaderFrame>
    <ReaderPlayback open={more()} onOpenChange={more.set} position={page} count={props.pages} move={move} scope={t("gallery.AllPages")}>
      <If when={!continuous() && !fitWidth()}><OrientationActions mirrored={mirrored()}
        rotate={() => applyOrientation(() => rotation.set((rotation()+1)%4))}
        mirror={() => applyOrientation(() => mirrored.set(!mirrored()))}
        reset={() => applyOrientation(() => { rotation.set(0); mirrored.set(false); })}/></If>
      <If when={props.online}><AppButton testID="reader-original" icon="image"
        label={original() ? t("gallery.PreviewImage") : t("gallery.Original")}
        onPress={() => { original.set(!original()); more.set(false); }}/></If>
      <If when={props.workControls?.previous}><AppButton icon="back" disabled={props.workControls!.busy()}
        label={t("gallery.PrevNamed", {title:props.workControls!.previous!.title})}
        onPress={() => props.workControls!.choose(props.workControls!.previous!)}/></If>
      <If when={props.workControls?.next}><AppButton icon="chevron-right" disabled={props.workControls!.busy()}
        label={t("gallery.NextNamed", {title:props.workControls!.next!.title})}
        onPress={() => props.workControls!.choose(props.workControls!.next!)}/></If>
      <If when={props.workControls?.error()}><Text class="text-destructive" accessibilityLiveRegion="polite">{props.workControls!.error()}</Text></If>
    </ReaderPlayback>
  </View>;
}
