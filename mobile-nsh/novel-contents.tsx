import { t } from "nsh/i18n";
import { fontScale, List, nativeComponent, platform, signal, Text, token, View, windowSize } from "nsh";
import { AppButton } from "./ui/button";
import { Chip } from "./ui/chip";
import { MobileSession, Novel } from "pixeval/reader";
import { ReaderSheet } from "./reader-sheet";
import { ShareFile } from "./share-file";

const ChapterList = nativeComponent<{
  model: { identity: string; labels: string[]; page: number };
  appearance: { foreground: string; selectedForeground: string; selectedBackground: string; fontScale: number };
}, { choose: { identity: string; page: number } }>("pixeval.chapter-list", {
  props: ["model", "appearance"], events: ["choose"],
});

export function NovelContents(props: { page: number; titles: string[]; choose: (page: number, mounted?: () => void) => void; identity: string; title: string }) {
  const open = signal(false);
  const inline = platform.os === "android";
  const nativeChapters = inline && typeof MobileSession !== "undefined" && "supportsNativeChapters" in MobileSession &&
    typeof MobileSession.supportsNativeChapters === "function" && MobileSession.supportsNativeChapters();
  const exporting = signal(false);
  const format = signal("epub");
  const opening = signal<number | undefined>(undefined);
  let selection = 0;
  let pending: number | undefined;
  const pages = () => Array.from({ length: props.titles.length }, (_, page) => page);
  function label(page: number) {
    return props.titles[page] ? t("reader.PageTitle", {page: page + 1, title: props.titles[page]}) : t("reader.Page", {page: page + 1});
  }
  function setOpen(next: boolean) {
    selection++;
    opening.set(undefined);
    open.set(next);
  }
  function chooseInline(page: number) {
    if (opening() === page) return;
    if (page === props.page) { setOpen(false); return; }
    const request = ++selection;
    opening.set(page);
    props.choose(page, () => {
      if (request === selection) setOpen(false);
    });
  }
  return (
    <>
      <AppButton variant="tonal" icon="book" testID="novel-contents-trigger" label={t("reader.ContentsPage", {page: props.page + 1, total: props.titles.length})} accessibilityLabel={t("reader.OpenContents")}
        accessibilityValue={{ text: label(props.page) }} onPress={() => { exporting.set(false); setOpen(true); }}/>
      <ReaderSheet inline={inline} fullScreen={inline} open={open()} change={setOpen} name={t("reader.BookContents")} padding={12}
        closed={() => {
          if (pending === undefined) return;
          const next = pending;
          pending = undefined;
          props.choose(next);
        }}>
        <View class="flex-row flex-wrap items-center justify-between gap-2 py-2">
          <Text role="header" class="shrink text-lg font-semibold text-card-foreground">{exporting() ? t("reader.Export") : t("reader.Contents")}</Text>
          <AppButton variant="tonal" label={exporting() ? t("reader.BackToContents") : t("reader.Export")} onPress={() => {
            selection++;
            opening.set(undefined);
            exporting.set(!exporting());
          }}/>
          <AppButton variant="ghost" label={t("files.Close")} onPress={() => setOpen(false)}/>
        </View>
        <If when={opening() !== undefined}><Text accessibilityLiveRegion="polite" class="text-card-foreground">
          {t("gallery.Loading")} · {label(opening() ?? props.page)}
        </Text></If>
        <If when={exporting()}><View class="gap-2 pb-3">
          <View class="flex-row flex-wrap gap-1">
            <Each of={["epub", "html", "md", "txt"]}>{item =>
              <Chip selected={format() === item()} label={item() === "md" ? "Markdown" : item().toUpperCase()} onPress={() => format.set(item())}/>
            }</Each>
          </View>
          <ShareFile title={props.title} label={t("reader.Share")} file={() => Novel.export(props.identity, format())} />
        </View></If>
        <If when={!exporting() && nativeChapters}>
          <ChapterList testID="novel-contents" style={{ flex: 1 }}
            model={{ identity: props.identity, labels: props.titles.map((_, index) => label(index)), page: props.page }}
            appearance={{ foreground: token("card-foreground"), selectedForeground: token("accent-foreground"),
              selectedBackground: token("accent"), fontScale: fontScale() }}
            onChoose={({ identity, page }) => {
              if (!open() || exporting() || identity !== props.identity || !Number.isInteger(page) || page < 0 || page >= props.titles.length) return;
              chooseInline(page);
            }}/>
        </If>
        <If when={!exporting() && !nativeChapters}><List testID="novel-contents" each={pages()} keyExtractor={(page) => String(page)}
          initialScrollIndex={props.page} estimatedItemSize={48}
          style={inline ? { flex: 1 } : { height: Math.min(windowSize().height * 0.55, props.titles.length * 48) }}>
          {(page) => (
            <AppButton variant={page() === props.page ? "tonal" : "ghost"} class="h-12 justify-start px-2" accessibilityLabel={label(page())}
              selected={page() === props.page}
              onPress={() => {
                if (inline) chooseInline(page());
                else { pending = page(); open.set(false); }
              }}>
              <Text class={page() === props.page ? "truncate font-bold text-accent-foreground" : "truncate text-card-foreground"}>{label(page())}</Text>
            </AppButton>
          )}
        </List></If>
      </ReaderSheet>
    </>
  );
}
