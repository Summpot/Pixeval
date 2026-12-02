import { t } from "nsh/i18n";
import { type JSX, List, type ListRef, signal, Text, View } from "nsh";
import { ReaderSlider } from "./ui/reader-slider";
import { ComicPage } from "pixeval/reader";
import { AppButton } from "./ui/button";
import { Icon } from "./ui/icon";
import { BottomSheet } from "./ui/sheet";

export function PagePicker(props: {
  page: number;
  total: number;
  choose: (page: number) => void;
  thumbnail?: (page: number) => JSX.Element;
}) {
  const open = signal(false);
  const selected = signal(0);
  let pages: number[] | undefined;
  let initial = props.page;
  let strip!: ListRef;

  function pageNumbers() {
    const count = props.total;
    if (!pages || pages.length !== count) pages = Array.from({ length: count }, (_, page) => page);
    return pages;
  }
  function currentSelection() {
    return Math.min(selected(), Math.max(0, props.total - 1));
  }
  function show() {
    if (props.total < 1) return;
    initial = Math.min(Math.max(0, props.page), props.total - 1);
    selected.set(initial);
    open.set(true);
  }
  function confirm() {
    open.set(false);
    // Staying on this page preserves the current position inside a long image.
    const next = currentSelection();
    if (props.total > 0 && next !== props.page) props.choose(next);
  }

  return <>
    <AppButton testID="reader-page-picker" variant="ghost" size="sm"
      accessibilityLabel={t("gallery.Pick")}
      accessibilityValue={{ text: t("gallery.Position", {page: props.page + 1, total: props.total}) }}
      onPress={show}>
      <Icon name="grid" size={18} color="#ffffff" />
      <Text class="text-sm font-semibold text-white" style={{numberOfLines: 1}}>{`${props.page + 1} / ${props.total}`}</Text>
    </AppButton>
    <BottomSheet testID="reader-pages-sheet" title={t("gallery.Picker")} open={open()} onOpenChange={open.set}
      footer={<View class="flex-row gap-2">
        <AppButton testID="reader-pages-cancel" variant="outline" label={t("files.Cancel")} onPress={() => open.set(false)} />
        <AppButton testID="reader-pages-apply" class="flex-1" variant="primary"
          disabled={props.total < 1} label={t("gallery.Go", {page: currentSelection() + 1})} onPress={confirm} />
      </View>}>
      <If when={open()}>
        <List ref={strip} horizontal each={pageNumbers()} initialScrollIndex={Math.min(initial, Math.max(0, props.total - 1))} estimatedItemSize={80}
          scrollbar={false} style={{height: 116}}>
          {page => <View testID={`pick-page-${page()}`} role="button" focusable
            accessibilityLabel={t("gallery.Preview", {page: page() + 1})}
            accessibilityState={{selected: currentSelection() === page()}} onPress={() => selected.set(page())}
            class="p-1" style={{width: 80, height: 116}}>
            <View class={currentSelection() === page()
              ? "flex-1 overflow-hidden rounded-xl border-2 border-primary bg-accent"
              : "flex-1 overflow-hidden rounded-xl border border-border bg-muted"}>
              <View class="flex-1">{props.thumbnail ? props.thumbnail(page()) : <ComicPage page={page()} thumbnail />}</View>
              <Text class="text-center text-sm font-semibold text-foreground">{page() + 1}</Text>
            </View>
          </View>}
        </List>
        <If when={props.total > 1}>
          <ReaderSlider testID="reader-page-slider" accessibilityLabel={t("gallery.Number")}
            value={currentSelection() + 1} min={1} max={props.total} step={1}
            onChange={({value}) => selected.set(Number(value) - 1)}
            onChangeEnd={({value}) => strip.scrollToIndex({index: Number(value) - 1, viewPosition: .5, animated: false})} />
        </If>
      </If>
    </BottomSheet>
  </>;
}
