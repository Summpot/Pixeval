import { t } from "nsh/i18n";
import { List, type ListRef, safeArea, signal, Text, View } from "nsh";
import { Button, Sheet, Slider } from "nsh/base";
import { ComicPage } from "pixeval/reader";

export function PagePicker(props: { page: number; total: number; choose: (page: number) => void }) {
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
    // Confirming the current page also preserves the position inside a long image.
    if (selected() !== props.page) props.choose(selected());
  }
  return (
    <>
      <Button accessibilityLabel={t("gallery.Pick")} accessibilityValue={{ text: t("gallery.Position", { page: props.page + 1, total: props.total }) }}
        class="min-h-11 min-w-20 items-center justify-center" onPress={show}>
        <Text>{`${props.page + 1} / ${props.total}`}</Text>
      </Button>
      <Sheet open={open()} onOpenChange={({ open: next }) => open.set(next)} closeOnSwipe
        accessibilityLabel={t("gallery.Picker")} backdropClass="bg-scrim" popupClass="rounded-t-2xl bg-background"
        popupStyle={{ paddingHorizontal: 12, paddingTop: 8, paddingBottom: safeArea().bottom + 4 }}>
        <If when={open()}>
          <View class="flex-row items-center justify-between">
            <Text class="text-lg font-semibold">{t("gallery.Pick")}</Text>
            <Button onPress={() => open.set(false)} class="min-h-11 min-w-14 items-center justify-center"><Text>{t("files.Cancel")}</Text></Button>
          </View>
          <List ref={strip} horizontal each={pages} initialScrollIndex={initial} estimatedItemSize={76}
            scrollbar={false} style={{ height: 98 }}>
            {(page) => (
              <View role="button" testID={`pick-page-${page()}`} accessibilityLabel={t("gallery.Preview", { page: page() + 1 })} onPress={() => selected.set(page())}
                accessibilityState={{ selected: selected() === page() }}
                style={{ width: 76, height: 98, padding: 4 }} class={selected() === page() ? "bg-muted rounded-lg" : ""}>
                <ComicPage page={page()} thumbnail />
                <Text style={{ textAlign: "center" }}>{page() + 1}</Text>
              </View>
            )}
          </List>
          <Slider value={selected() + 1} min={1} max={props.total} step={1} accessibilityLabel={t("gallery.Number")}
            onChange={({ value }) => selected.set(Number(value) - 1)}
            onChangeEnd={({ value }) => strip.scrollToIndex({ index: Number(value) - 1, viewPosition: 0.5, animated: false })}
            class="h-11 justify-center" trackClass="h-11 justify-center px-2"
            indicatorClass="h-2 rounded-full bg-muted" rangeClass="h-full rounded-full bg-primary"
            thumbClass="size-5 rounded-full bg-primary" />
          <Button class="min-h-11 items-center justify-center" onPress={confirm}>
            <Text>{t("gallery.Go", { page: selected() + 1 })}</Text>
          </Button>
        </If>
      </Sheet>
    </>
  );
}
