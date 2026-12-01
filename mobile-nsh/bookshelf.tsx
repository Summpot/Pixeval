import { t } from "nsh/i18n";
import { cleanup, List, signal, Text, View } from "nsh";
import { NavPage } from "nsh/base";
import { IconButton } from "./ui/button";
import { EmptyState, ErrorBanner, Skeleton } from "./ui/controls";
import { Badge } from "./ui/chip";
import { GroupedList, ListRow } from "./ui/surface";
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
  return <NavPage title={t("shell.Books")}>
    <View class="flex-1 gap-2 bg-background px-3">
      <View class="flex-row items-center justify-between gap-2">
        <Text class="flex-1 text-sm text-muted-foreground">{t("gallery.LocalFormats")}</Text>
        <IconButton icon="refresh" accessibilityLabel={t("discovery.Refresh")} disabled={busy()} onPress={refresh}/>
      </View>
      <If when={busy() && !books().length}><Skeleton height={70}/></If>
      <If when={error()}><ErrorBanner message={error()}/></If>
      <If when={!busy() && !error() && !books().length}><EmptyState icon="library" title={t("gallery.NoBooks")}/></If>
      <List testID="bookshelf-list" each={books()} keyExtractor={item => item.id} estimatedItemSize={80} style={{flex:1}}>
        {item => <View class="pb-2"><GroupedList>
          <ListRow title={item().title} subtitle={item().author} accessibilityLabel={item().title} disabled={busy()}
            icon={item().novel ? "book" : "layers"} divider={false}
            badge={<Badge label={item().novel ? "EPUB" : t("gallery.Archive")}/>} onPress={() => open(item())}/>
        </GroupedList></View>}
      </List>
    </View>
  </NavPage>;
}
