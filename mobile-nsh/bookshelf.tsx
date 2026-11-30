import { t } from "nsh/i18n";
import { cleanup, List, signal, Text, View } from "nsh";
import { Button, NavPage } from "nsh/base";
import { Bookshelf } from "pixeval/reader";

type Item = Awaited<ReturnType<typeof Bookshelf.list>>[number];
type Book = NonNullable<Awaited<ReturnType<typeof Bookshelf.open>>>;

export function DownloadedBooks(props: { read: (book: Book, novel: boolean) => void }) {
  const books = signal<Item[]>([]);
  const busy = signal(false);
  const error = signal("");
  let active = true;
  cleanup(() => {
    active = false;
    Bookshelf.cancel();
  });
  async function run(action: () => Promise<void>) {
    if (busy()) return;
    busy.set(true);
    error.set("");
    try {
      await action();
    } catch (failure) {
      if (active) error.set(failure instanceof Error ? failure.message : String(failure));
    } finally {
      if (active) busy.set(false);
    }
  }
  function refresh() {
    return run(async () => {
      const items = await Bookshelf.list();
      if (active) books.set(items);
    });
  }
  function open(item: Item) {
    return run(async () => {
      const book = await Bookshelf.open(item.id);
      if (active && book) props.read(book, item.novel);
    });
  }
  void refresh();
  return (
    <NavPage title={t("shell.Books")}>
      <View class="flex-1 px-3">
        <View class="flex-row items-center justify-between">
          <Text>{t("gallery.LocalFormats")}</Text>
          <Button class="min-h-11 min-w-14 items-center justify-center" disabled={busy()} onPress={refresh}><Text>{t("discovery.Refresh")}</Text></Button>
        </View>
        <If when={busy()}><Text>{t("links.Loading")}</Text></If>
        <If when={error()}><Text>{error()}</Text></If>
        <If when={!busy() && !error() && !books().length}><Text>{t("gallery.NoBooks")}</Text></If>
        <List each={books()} keyExtractor={(item) => item.id} estimatedItemSize={64} style={{ flex: 1 }}>
          {(item) => (
            <Button class="min-h-16 justify-center py-2" disabled={busy()} onPress={() => open(item())}>
              <Text class="text-base font-semibold">{item().title}</Text>
              <Text>{[item().novel ? "EPUB" : t("gallery.Archive"), item().author].filter(Boolean).join(" · ")}</Text>
            </Button>
          )}
        </List>
      </View>
    </NavPage>
  );
}
