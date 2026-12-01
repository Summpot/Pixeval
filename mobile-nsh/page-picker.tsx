import { t } from "nsh/i18n";
import { type JSX, List, type ListRef, signal, Text, View } from "nsh";
import { Slider } from "nsh/base";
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
  const pages = Array.from({ length: props.total }, (_, page) => page);
  let initial = props.page;
  let strip!: ListRef;

  function show() {
    initial = props.page;
    selected.set(initial);
    open.set(true);
  }
  function confirm() {
    open.set(false);
    // Staying on this page preserves the current position inside a long image.
    if (selected() !== props.page) props.choose(selected());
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
          label={t("gallery.Go", {page: selected() + 1})} onPress={confirm} />
      </View>}>
      <If when={open()}>
        <List ref={strip} horizontal each={pages} initialScrollIndex={initial} estimatedItemSize={80}
          scrollbar={false} style={{height: 116}}>
          {page => <View testID={`pick-page-${page()}`} role="button" focusable
            accessibilityLabel={t("gallery.Preview", {page: page() + 1})}
            accessibilityState={{selected: selected() === page()}} onPress={() => selected.set(page())}
            class="p-1" style={{width: 80, height: 116}}>
            <View class={selected() === page()
              ? "flex-1 overflow-hidden rounded-xl border-2 border-primary bg-accent"
              : "flex-1 overflow-hidden rounded-xl border border-border bg-muted"}>
              <View class="flex-1">{props.thumbnail ? props.thumbnail(page()) : <ComicPage page={page()} thumbnail />}</View>
              <Text class="text-center text-sm font-semibold text-foreground">{page() + 1}</Text>
            </View>
          </View>}
        </List>
        <If when={props.total > 1}>
          <Slider testID="reader-page-slider" accessibilityLabel={t("gallery.Number")}
            value={selected() + 1} min={1} max={props.total} step={1}
            onChange={({value}) => selected.set(Number(value) - 1)}
            onChangeEnd={({value}) => strip.scrollToIndex({index: Number(value) - 1, viewPosition: .5, animated: false})}
            class="min-h-11 justify-center" trackClass="h-11 justify-center px-2"
            indicatorClass="h-2 rounded-full bg-muted" rangeClass="h-full rounded-full bg-primary"
            thumbClass="size-5 rounded-full bg-primary" />
        </If>
      </If>
    </BottomSheet>
  </>;
}
