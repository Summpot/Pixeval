import { cleanup, Scroll, signal, Text, View } from "nsh";
import { Button, MenuButton, NavPage } from "nsh/base";
import { ComicPage, Manga } from "pixeval/reader";
import { continuousLayout, type GalleryAnchor } from "./gallery-layout";
import { PagePicker } from "./page-picker";
import { VirtualPages } from "./virtual-pages";
import { ShareFile } from "./share-file";
import { ReaderPlayback } from "./reader-playback";

export function Reader(props: { title: string; pages: number; start: number; online?:boolean }) {
  const original = signal(false);
  const rotation = signal(0), mirrored = signal(false), tools = signal(true);
  let zoom = 1;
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
    zoom = 1;
    remember({ page: to, fraction: 0 });
  }
  function tapPage(x:number, pointer:boolean) {
    if(pointer && zoom<=1.01 && width()>0) {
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
    <NavPage title={props.title} headerVisible={tools()}>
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
                    <Scroll maximumZoomScale={4} centerContent class="flex-1" onScroll={event=>{zoom=event.zoomScale;}}>
                      <View class="items-center justify-center" style={{width:width(),height:height()}}
                        accessibilityLabel="阅读画面" onPress={event=>tapPage(event.position.x,event.clickCount>0)}>
                        <View style={{width:rotation()%2?height():width(),height:rotation()%2?width():height(),
                          flexShrink:0,transform:[{scaleX:mirrored()?-1:1},{rotate:`${90*rotation()}deg`}]}}>
                          <ComicPage page={current()} original={original()} />
                        </View>
                      </View>
                    </Scroll>
                  </If>
                  <If when={fitWidth()}>
                    <Scroll testID="long-reader" class="flex-1" contentOffset={{ y: scaledHeight() * startFraction }}
                      onScroll={({ offset, contentSize }) => {
                        if (!continuous() && current() === page() && contentSize.height > 0)
                          anchor = { page: current(), fraction: Math.max(0, Math.min(1, offset.y / contentSize.height)) };
                      }}>
                      <View style={{ minHeight: scaledHeight() }} accessibilityLabel="阅读画面"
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
        <If when={props.pages > 1}><ReaderPlayback position={page} count={props.pages} move={move} scope="当前作品的全部页面" /></If>
        <View class="flex-row items-center justify-between">
          <Button class="min-h-11 justify-center" disabled={page() === 0} onPress={() => move(page() - 1)}><Text>上一页</Text></Button>
          <If when={props.pages > 1}><PagePicker page={page()} total={props.pages} choose={move} /></If>
          <If when={props.pages === 1}><Text>1 / 1</Text></If>
          <Button class="min-h-11 justify-center" disabled={page() + 1 === props.pages} onPress={() => move(page() + 1)}><Text>下一页</Text></Button>
        </View>
        <View class="flex-row flex-wrap items-center justify-center gap-2">
          <If when={!fitWidth() && !continuous()}><MenuButton class="min-h-11" accessibilityLabel="画面方向"
            items={[{id:"rotate",label:"顺时针旋转 90°"},{id:"mirror",label:"水平镜像",checked:mirrored()},{id:"reset",label:"还原方向"}]}
            onSelect={({id})=>{if(id==="rotate")rotation.set((rotation()+1)%4);else if(id==="mirror")mirrored.set(!mirrored());else{rotation.set(0);mirrored.set(false);}}}>
            <Text>方向</Text></MenuButton></If>
          <ShareFile image label="分享本页" title={`${props.title} · 第 ${page() + 1} 页`} file={() => Manga.shareFile(page())} />
           <If when={props.online}><Button class="min-h-11" onPress={()=>original.set(!original())}>
             <Text>{original()?"使用预览图":"查看原图"}</Text></Button></If>
          <If when={!continuous()}>
            <Button class="min-h-11 justify-center" onPress={() => {
              anchor = { page: page(), fraction: 0 };
              fitWidth.set(!fitWidth());
            }}><Text>{fitWidth() ? "整页" : "适宽"}</Text></Button>
          </If>
          <If when={props.pages > 1}>
            <Button class="min-h-11 justify-center" disabled={loading()} onPress={switchMode}>
              <Text>{loading() ? "正在读取页面尺寸…" : continuous() ? "逐页阅读" : "连续阅读"}</Text>
            </Button>
          </If>
        </View>
      </View></If>
    </NavPage>
  );
}
