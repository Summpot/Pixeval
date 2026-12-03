import { computed, effect, pixelRatio, Scroll, type ScrollRef, signal, untracked, View } from "nsh";
import type { JSX } from "nsh";
import { anchorAt, type GalleryAnchor, type GalleryCard, visibleWindow, type WaterfallLayout } from "./gallery-layout";

export function VirtualPages(props: {
  layout: (width: number) => WaterfallLayout;
  testID: string;
  render: (card: GalleryCard) => JSX.Element;
  onEndReached?: () => void;
  onRefresh?: () => void;
  refreshing?: boolean;
  onJumpReady?: (jump: (page: number) => void) => void;
  alignLastPage?: boolean;
  anchor: GalleryAnchor;
  remember: (anchor: GalleryAnchor) => void;
}) {
  const height = signal(1);
  let anchor = props.anchor;
  let lastWidth = 0;
  function contentHeight(layout: WaterfallLayout, viewport: number) {
    // Let a requested final page reach the top even when it is shorter
    // than the screen, so jumping to it keeps its page number and anchor.
    return props.alignLastPage ? Math.max(layout.height, layout.cards[layout.cards.length - 1].y + viewport) : layout.height;
  }
  function place(width: number, viewport: number) {
    const layout = props.layout(width);
    const card = layout.cards[anchor.page];
    const start = Math.max(0, Math.min(contentHeight(layout, viewport) - viewport, card.y + card.height * anchor.fraction));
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
          // Width changes project the remembered card into a different set of columns.
          // Re-reading that initial offset may select a different overlapping card.
          let restoring = true;
          let scroll!: ScrollRef;
          props.onJumpReady?.((page) => {
            const card = layout.cards[page];
            if (card) {
              restoring = false;
              scroll.scrollTo({ y: card.y, animated: false });
            }
          });
          const visible = visibleWindow(layout);
          const cards = computed(() => visible(top() - height() / 2, top() + height() * 1.5));
          let notified = false;
          effect(() => {
            const load = props.onEndReached;
            if (!load) return;
            const viewport = height();
            const gap = layout.height - top() - viewport;
            if (gap > Math.min(160, viewport / 3)) {
              notified = false;
            } else if (!notified) {
              notified = true;
              untracked(load);
            }
          });
          function remember(y: number) {
            if (untracked(() => positioned()[0]?.layout) !== layout) return;
            top.set(y);
            if (restoring) {
              const scale = pixelRatio();
              if (Math.round(y * scale) === Math.round(start * scale)) return;
              restoring = false;
            }
            anchor = anchorAt(layout, y);
            props.remember(anchor);
          }
          return (
            <Scroll ref={scroll} testID={props.testID} class="flex-1" contentOffset={{ y: start }}
              onRefresh={props.onRefresh} refreshing={props.refreshing}
              onScrollDragStart={() => { restoring = false; }}
              onScroll={({ offset }) => remember(offset.y)}>
              <View style={{ height: contentHeight(layout, height()) }}>
                <Each of={cards()} key={(card) => card.page}>
                  {(card) => (
                    <View style={{ position: "absolute", top: card().y, left: card().x, width: card().width, height: card().height }}>
                      {props.render(card())}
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
