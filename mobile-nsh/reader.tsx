import { t } from "nsh/i18n";
import { cleanup, Scroll, signal, Text, View } from "nsh";
import { Button, MenuButton, NavPage } from "nsh/base";
import { ComicPage, Manga, OnlineArt } from "pixeval/reader";
import { adjacentWorks, type ReaderFlow } from "./reader-flow";
import { continuousLayout, type GalleryAnchor } from "./gallery-layout";
import { PagePicker } from "./page-picker";
import { VirtualPages } from "./virtual-pages";
import { ShareFile } from "./share-file";
import { PixelReader } from "./pixel-reader";
import { ReaderPlayback } from "./reader-playback";

export type PagedWork = {id: string; title: string; pages: number};
type WorkChoice = {id: string; title: string};
type WorkControls = {previous?: WorkChoice; next?: WorkChoice; busy: () => boolean;
  error: () => string; choose: (work: WorkChoice) => void};

export function OnlinePageReader(props: {book: PagedWork; start: number; flow: ReaderFlow;
  open: typeof OnlineArt.openPages; changed: (work: PagedWork) => void}) {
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
  return <NavPage title={current().book.title} headerVisible={tools()}><Each of={[current()]} key={item => item.book.id}>{item => {
    const controls = {...adjacentWorks(props.flow, item().book.id), busy, error, choose};
    return <ReadingPages title={item().book.title} pages={item().book.pages} start={item().start} online tools={tools} workControls={controls}/>;
  }}</Each></NavPage>;
}

type PageProps = { title: string; pages: number; start: number; online?: boolean };
export function Reader(props: PageProps) {
  const tools = signal(true);
  return <NavPage title={props.title} headerVisible={tools()}><ReadingPages {...props} tools={tools}/></NavPage>;
}

function ReadingPages(props: PageProps & {tools: ReturnType<typeof signal<boolean>>; workControls?: WorkControls}) {
  const original = signal(false);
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
  return (
    <View class="flex-1">
      <View class="flex-1" onLayout={({ bounds }) => {
        width.set(bounds.size.width);
        height.set(bounds.size.height);
      }}>
        <If when={continuous()}>
          <VirtualPages testID="continuous-reader" alignLastPage
            layout={(w) => continuousLayout(ratios, w)} anchor={anchor} remember={remember}
            onJumpReady={(fn) => { jump = fn; }}
            render={(card) => <ComicPage page={card.page} original={original()} readingWidth={Math.max(1, Math.round(card.width))} />} />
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
      </View>
      <If when={error()}><Text>{error()}</Text></If>
      <If when={tools()}><View class="px-3">
        <If when={props.workControls}><View>
          <View class="flex-row justify-between">
            <If when={props.workControls!.previous}><Button class="min-h-11" disabled={props.workControls!.busy()}
              accessibilityLabel={t("gallery.PrevNamed", { title: props.workControls!.previous!.title })} onPress={() => props.workControls!.choose(props.workControls!.previous!)}><Text>{t("gallery.Prev")}</Text></Button></If>
            <If when={props.workControls!.next}><Button class="min-h-11" disabled={props.workControls!.busy()}
              accessibilityLabel={t("gallery.NextNamed", { title: props.workControls!.next!.title })} onPress={() => props.workControls!.choose(props.workControls!.next!)}><Text>{t("gallery.Next")}</Text></Button></If>
          </View>
          <If when={props.workControls!.error()}><Text>{props.workControls!.error()}</Text></If>
        </View></If>
        <If when={props.pages > 1}><ReaderPlayback position={page} count={props.pages} move={move} scope={t("gallery.AllPages")} /></If>
        <View class="flex-row items-center justify-between">
          <Button class="min-h-11 justify-center" disabled={page() === 0} onPress={() => move(page() - 1)}><Text>{t("reader.PrevPage")}</Text></Button>
          <If when={props.pages > 1}><PagePicker page={page()} total={props.pages} choose={move} /></If>
          <If when={props.pages === 1}><Text>1 / 1</Text></If>
          <Button class="min-h-11 justify-center" disabled={page() + 1 === props.pages} onPress={() => move(page() + 1)}><Text>{t("reader.NextPage")}</Text></Button>
        </View>
        <View class="flex-row flex-wrap items-center justify-center gap-2">
          <If when={!fitWidth() && !continuous()}><MenuButton class="min-h-11" accessibilityLabel={t("gallery.Orientation")}
            items={[{id:"rotate",label:t("gallery.Rotate")},{id:"mirror",label:t("gallery.Mirror"),checked:mirrored()},{id:"reset",label:t("gallery.Reset")}]}
            onSelect={({id})=>{if(id==="rotate")rotation.set((rotation()+1)%4);else if(id==="mirror")mirrored.set(!mirrored());else{rotation.set(0);mirrored.set(false);}}}>
            <Text>{t("gallery.Direction")}</Text></MenuButton></If>
           <If when={props.online}><Button class="min-h-11" onPress={()=>original.set(!original())}>
             <Text>{original()?t("gallery.PreviewImage"):t("gallery.Original")}</Text></Button></If>
          <If when={!continuous()}>
            <Button class="min-h-11 justify-center" onPress={() => {
              anchor = { page: page(), fraction: 0 };
              fitWidth.set(!fitWidth());
            }}><Text>{fitWidth() ? t("gallery.FitPage") : t("gallery.FitWidth")}</Text></Button>
          </If>
          <If when={props.pages > 1}>
            <Button class="min-h-11 justify-center" disabled={loading()} onPress={switchMode}>
              <Text>{loading() ? t("gallery.LoadingSizes") : continuous() ? t("gallery.Paged") : t("gallery.Continuous")}</Text>
            </Button>
          </If>
        </View>
        <ShareFile image label={t("gallery.SharePage")} title={props.title + " · " + t("reader.Page", { page: page() + 1 })} file={() => Manga.shareFile(page())} />
      </View></If>
    </View>
  );
}
