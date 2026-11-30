import { List, signal, Text, View, windowSize } from "nsh";
import { Button } from "nsh/base";
import { Novel } from "pixeval/reader";
import { ReaderSheet } from "./reader-sheet";

export function NovelContents(props: { page: number; titles: string[]; choose: (page: number) => void }) {
  const open = signal(false);
  const inline = signal(false);
  const mode = Novel.useActivityPanels();
  let pending: number | undefined;
  const pages = Array.from({ length: props.titles.length }, (_, page) => page);
  function label(page: number) {
    return props.titles[page] ? `第 ${page + 1} 页 · ${props.titles[page]}` : `第 ${page + 1} 页`;
  }
  return (
    <>
      <Button class="min-h-11 min-w-20 items-center justify-center" accessibilityLabel="打开小说目录"
        accessibilityValue={{ text: label(props.page) }} onPress={async () => { inline.set(await mode); open.set(true); }}>
        <Text>{`目录 · ${props.page + 1} / ${pages.length}`}</Text>
      </Button>
      <ReaderSheet inline={inline()} open={open()} change={next => open.set(next)} name="小说目录" padding={12}
        closed={() => {
          if (pending === undefined) return;
          const next = pending;
          pending = undefined;
          props.choose(next);
        }}>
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
              onPress={() => {
                if (inline()) { open.set(false); props.choose(page()); }
                else { pending = page(); open.set(false); }
              }}>
              <Text class={page() === props.page ? "truncate font-bold" : "truncate"}>{label(page())}</Text>
            </Button>
          )}
        </List>
      </ReaderSheet>
    </>
  );
}
