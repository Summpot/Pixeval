import { t } from "nsh/i18n";
import { List, platform, signal, Text, View, windowSize } from "nsh";
import { Button } from "nsh/base";
import { Novel } from "pixeval/reader";
import { ReaderSheet } from "./reader-sheet";
import { ShareFile } from "./share-file";

export function NovelContents(props: { page: number; titles: string[]; choose: (page: number) => void; identity: string; title: string }) {
  const open = signal(false);
  const inline = platform.os === "android";
  const exporting = signal(false);
  const format = signal("epub");
  let pending: number | undefined;
  const pages = Array.from({ length: props.titles.length }, (_, page) => page);
  function label(page: number) {
    return props.titles[page] ? t("reader.PageTitle", {page: page + 1, title: props.titles[page]}) : t("reader.Page", {page: page + 1});
  }
  return (
    <>
      <Button class="min-h-11 min-w-20 items-center justify-center" accessibilityLabel={t("reader.OpenContents")}
        accessibilityValue={{ text: label(props.page) }} onPress={() => { exporting.set(false); open.set(true); }}>
        <Text>{t("reader.ContentsPage", {page: props.page + 1, total: pages.length})}</Text>
      </Button>
      <ReaderSheet inline={inline} fullScreen={inline} open={open()} change={next => open.set(next)} name={t("reader.BookContents")} padding={12}
        closed={() => {
          if (pending === undefined) return;
          const next = pending;
          pending = undefined;
          props.choose(next);
        }}>
        <View class="flex-row items-center justify-between">
          <Text class="text-lg font-semibold">{exporting() ? t("reader.Export") : t("reader.Contents")}</Text>
          <Button class="min-h-11" onPress={() => exporting.set(!exporting())}>
            <Text>{exporting() ? t("reader.BackToContents") : t("reader.Export")}</Text>
          </Button>
          <Button class="min-h-11 min-w-14 justify-center" onPress={() => open.set(false)}><Text>{t("files.Close")}</Text></Button>
        </View>
        <If when={exporting()}><View class="gap-2 pb-3">
          <View class="flex-row flex-wrap gap-1">
            <Each of={["epub", "html", "md", "txt"]}>{item =>
              <Button class="min-h-11" accessibilityState={{selected: format() === item()}} onPress={() => format.set(item())}>
                <Text>{item() === "md" ? "Markdown" : item().toUpperCase()}</Text></Button>
            }</Each>
          </View>
          <ShareFile title={props.title} label={t("reader.Share")} file={() => Novel.export(props.identity, format())} />
        </View></If>
        <If when={!exporting()}><List testID="novel-contents" each={pages} keyExtractor={(page) => String(page)}
          initialScrollIndex={props.page} estimatedItemSize={48}
          style={inline ? { flex: 1 } : { height: Math.min(windowSize().height * 0.55, pages.length * 48) }}>
          {(page) => (
            <Button class="h-12 justify-center px-2" accessibilityLabel={label(page())}
              accessibilityState={{ selected: page() === props.page }}
              onPress={() => {
                if (inline) { open.set(false); props.choose(page()); }
                else { pending = page(); open.set(false); }
              }}>
              <Text class={page() === props.page ? "truncate font-bold" : "truncate"}>{label(page())}</Text>
            </Button>
          )}
        </List></If>
      </ReaderSheet>
    </>
  );
}
