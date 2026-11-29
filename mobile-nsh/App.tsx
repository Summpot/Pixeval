import { cleanup, List, mount, Scroll, signal, Text, View } from "nsh";
import { Button, createNavStack, NavPage, NavStack } from "nsh/base";
import { Window } from "nsh/desktop";
import { ComicPage, Manga } from "pixeval/reader";

type Route =
  | { name: "library" }
  | { name: "pages"; title: string; pages: number }
  | { name: "reader"; title: string; pages: number; start: number };

const nav = createNavStack<Route>([{ name: "library" }]);

function Library() {
  const opening = signal(false);
  const error = signal("");
  async function openComic() {
    if (opening()) return;
    opening.set(true);
    error.set("");
    try {
      const book = await Manga.open();
      if (book) nav.push({ name: "pages", title: book.title, pages: book.pages });
    } catch (failure) {
      error.set(failure instanceof Error ? failure.message : String(failure));
    } finally {
      opening.set(false);
    }
  }
  return (
    <NavPage title="本地漫画">
      <View class="flex-1 justify-center gap-4 p-6">
        <Text class="text-xl font-semibold">阅读已下载的漫画</Text>
        <Text>从系统文件中选择 ZIP 或 CBZ 漫画，最大 64 MiB。</Text>
        <Button disabled={opening()} onPress={openComic}>
          <Text>{opening() ? "正在打开…" : "选择漫画文件"}</Text>
        </Button>
        <If when={error()}><Text>{error()}</Text></If>
      </View>
    </NavPage>
  );
}

function Pages(props: { title: string; pages: number }) {
  const items = Array.from({ length: props.pages }, (_, i) => i);
  cleanup(() => Manga.close());
  return (
    <NavPage title={props.title}>
      <List each={items} numColumns={2} estimatedItemSize={178} style={{ flex: 1 }}>
        {(index) => (
          <View role="button" accessibilityLabel={`阅读第 ${index() + 1} 页`}
            onPress={() => nav.push({ name: "reader", title: props.title, pages: props.pages, start: index() })}
            style={{ height: 178, padding: 6, gap: 4 }}>
            <ComicPage page={index()} thumbnail />
            <Text style={{ textAlign: "center" }}>{`第 ${index() + 1} 页`}</Text>
          </View>
        )}
      </List>
    </NavPage>
  );
}

function Reader(props: { title: string; pages: number; start: number }) {
  const page = signal(props.start);
  const fitWidth = signal(false);
  const width = signal(1);
  const height = signal(1);
  return (
    <NavPage title={props.title}>
      <View style={{ flex: 1 }} onLayout={({ bounds }) => {
        width.set(bounds.size.width);
        height.set(bounds.size.height);
      }}>
        <Each of={[page()]}>
          {(current) => (
            <View style={{ flex: 1 }}>
              <If when={!fitWidth()}>
                <Scroll maximumZoomScale={4} centerContent style={{ flex: 1 }}>
                  <View style={{ width: width(), height: height() }}>
                    <ComicPage page={current()} />
                  </View>
                </Scroll>
              </If>
              <If when={fitWidth()}>
                <Scroll testID="long-reader" style={{ flex: 1 }}>
                  <ComicPage page={current()} readingWidth={Math.max(1, Math.round(width()))} />
                </Scroll>
              </If>
            </View>
          )}
        </Each>
      </View>
      <View class="flex-row items-center justify-between gap-2 p-3">
        <Button disabled={page() === 0} onPress={() => page.set(page() - 1)}><Text>上一页</Text></Button>
        <Text>{`${page() + 1} / ${props.pages}`}</Text>
        <Button onPress={() => fitWidth.set(!fitWidth())}><Text>{fitWidth() ? "整页" : "适宽"}</Text></Button>
        <Button disabled={page() + 1 === props.pages} onPress={() => page.set(page() + 1)}><Text>下一页</Text></Button>
      </View>
    </NavPage>
  );
}

mount(() => (
  <Window id="main">
    <NavStack state={nav} style={{ flex: 1 }}>
      {(route) => {
        switch (route.name) {
          case "library": return <Library />;
          case "pages": return <Pages title={route.title} pages={route.pages} />;
          case "reader": return <Reader title={route.title} pages={route.pages} start={route.start} />;
        }
      }}
    </NavStack>
  </Window>
));
