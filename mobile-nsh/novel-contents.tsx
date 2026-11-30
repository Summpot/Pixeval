import { List, safeArea, signal, Text, View, windowSize } from "nsh";
import { Button, Sheet } from "nsh/base";

export function NovelContents(props: { page: number; titles: string[]; choose: (page: number) => void }) {
  const open = signal(false);
  let pending: number | undefined;
  const pages = Array.from({ length: props.titles.length }, (_, page) => page);
  function label(page: number) {
    return props.titles[page] ? `第 ${page + 1} 页 · ${props.titles[page]}` : `第 ${page + 1} 页`;
  }
  return (
    <>
      <Button class="min-h-11 min-w-20 items-center justify-center" accessibilityLabel="打开小说目录"
        accessibilityValue={{ text: label(props.page) }} onPress={() => open.set(true)}>
        <Text>{`目录 · ${props.page + 1} / ${pages.length}`}</Text>
      </Button>
      <Sheet open={open()} onOpenChange={({ open: next }) => open.set(next)} closeOnSwipe
        onClose={() => {
          if (pending === undefined) return;
          const next = pending;
          pending = undefined;
          props.choose(next);
        }}
        accessibilityLabel="小说目录" backdropClass="bg-scrim" popupClass="rounded-t-2xl bg-background"
        popupStyle={{ paddingHorizontal: 12, paddingBottom: safeArea().bottom + 4 }}>
        <View class="flex-row items-center justify-between">
          <Text class="text-lg font-semibold">目录</Text>
          <Button class="min-h-11 min-w-14 justify-center" onPress={() => open.set(false)}><Text>关闭</Text></Button>
        </View>
        <List testID="novel-contents" each={pages} keyExtractor={(page) => String(page)}
          initialScrollIndex={props.page} estimatedItemSize={48}
          style={{ height: Math.min(windowSize().height * 0.55, pages.length * 48) }}>
          {(page) => (
            <Button class="h-12 justify-center px-2" accessibilityLabel={label(page())}
              accessibilityState={{ selected: page() === props.page }}
              onPress={() => { pending = page(); open.set(false); }}>
              <Text class={page() === props.page ? "truncate font-bold" : "truncate"}>{label(page())}</Text>
            </Button>
          )}
        </List>
      </Sheet>
    </>
  );
}
