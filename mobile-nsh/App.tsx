import { cleanup, List, mount, Scroll, signal, Text, View } from "nsh";
import { Button, createNavStack, NavPage, NavStack, Slider } from "nsh/base";
import { Window } from "nsh/desktop";
import { ComicPage, Manga, Novel, NovelPage, Ugoira, UgoiraPlayer } from "pixeval/reader";

type Route =
  | { name: "library" }
  | { name: "pages"; title: string; pages: number }
  | { name: "novel"; title: string; pages: number; start: number }
  | { name: "animation"; title: string; frames: number; durationMs: number }
  | { name: "reader"; title: string; pages: number; start: number };

const nav = createNavStack<Route>([{ name: "library" }]);

function Library() {
  const opening = signal(false);
  const error = signal("");
  async function openBook(kind: "comic" | "novel" | "animation") {
    if (opening()) return;
    opening.set(true);
    error.set("");
    try {
      if (kind === "comic") {
        const book = await Manga.open();
        if (book) nav.push({ name: "pages", ...book });
      } else if (kind === "novel") {
        const book = await Novel.open();
        if (book) nav.push({ name: "novel", ...book });
      } else {
        const animation = await Ugoira.open();
        if (animation) nav.push({ name: "animation", ...animation });
      }
    } catch (failure) {
      error.set(failure instanceof Error ? failure.message : String(failure));
    } finally {
      opening.set(false);
    }
  }
  return (
    <NavPage title="本地阅读">
      <Scroll class="flex-1" contentClass="grow justify-center gap-4 p-6">
        <Text class="text-xl font-semibold">阅读已下载的作品</Text>
        <Text>选择 ZIP / CBZ 漫画或 Pixeval 导出的 EPUB 小说，最大 64 MiB。</Text>
        <Button class="min-h-11 justify-center" disabled={opening()} onPress={() => openBook("comic")}>
          <Text>选择漫画文件</Text>
        </Button>
        <Button class="min-h-11 justify-center" disabled={opening()} onPress={() => openBook("novel")}>
          <Text>选择小说文件</Text>
        </Button>
        <Button class="min-h-11 justify-center" disabled={opening()} onPress={() => openBook("animation")}>
          <Text>选择 Ugoira 动图</Text>
        </Button>
        <Text>动图先选 Pixiv 帧元数据 JSON，再选对应的原始 ZIP。</Text>
        <If when={opening()}><Text>正在打开…</Text></If>
        <If when={error()}><Text>{error()}</Text></If>
      </Scroll>
    </NavPage>
  );
}

function AnimationReader(props: { title: string; frames: number; durationMs: number }) {
  const current = signal(0);
  const start = signal(0);
  const playing = signal(true);
  const revision = signal(0);
  const error = signal("");
  function playFrom(frame: number, play: boolean) {
    error.set("");
    start.set(frame);
    playing.set(play);
    revision.set(revision() + 1);
  }
  cleanup(() => Ugoira.close());
  return (
    <NavPage title={props.title}>
      <UgoiraPlayer start={start()} playing={playing()} revision={revision()}
        onFrame={({ value }) => current.set(value)} onFailure={({ value }) => error.set(value)} />
      <View class="gap-2 p-3">
        <If when={error()}><Text>{error()}</Text></If>
        <Text>{`第 ${current() + 1} / ${props.frames} 帧 · 共 ${props.durationMs} 毫秒`}</Text>
        <If when={props.frames > 1}>
          <Slider value={current()} min={0} max={props.frames - 1} step={1}
            onChange={({ value }) => playFrom(Number(value), false)}
            accessibilityLabel="定位到帧" class="h-11 justify-center"
            trackClass="h-11 justify-center px-2" indicatorClass="h-2 rounded-full bg-muted" rangeClass="h-full rounded-full bg-primary"
            thumbClass="size-5 rounded-full bg-primary" />
        </If>
        <View class="flex-row justify-between">
          <Button class="min-h-11 min-w-20 items-center justify-center" disabled={props.frames === 1} onPress={() => playFrom(current(), !playing() || !!error())}>
            <Text>{playing() && !error() ? "暂停" : "播放"}</Text>
          </Button>
          <Button class="min-h-11 min-w-20 items-center justify-center" onPress={() => playFrom(0, true)}><Text>从头播放</Text></Button>
        </View>
      </View>
    </NavPage>
  );
}

function NovelReader(props: { title: string; pages: number; start: number }) {
  const page = signal(props.start);
  cleanup(() => Novel.close());
  return (
    <NavPage title={props.title}>
      <Each of={[page()]}>
        {(current) => <NovelPage page={current()} onJump={({ value }) => page.set(value)} />}
      </Each>
      <View class="flex-row items-center justify-between p-3">
        <Button disabled={page() === 0} onPress={() => page.set(page() - 1)}><Text>上一页</Text></Button>
        <Text>{`${page() + 1} / ${props.pages}`}</Text>
        <Button disabled={page() + 1 === props.pages} onPress={() => page.set(page() + 1)}><Text>下一页</Text></Button>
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
          case "novel": return <NovelReader title={route.title} pages={route.pages} start={route.start} />;
          case "animation": return <AnimationReader title={route.title} frames={route.frames} durationMs={route.durationMs} />;
          case "reader": return <Reader title={route.title} pages={route.pages} start={route.start} />;
        }
      }}
    </NavStack>
  </Window>
));
