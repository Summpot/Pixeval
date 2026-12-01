import { mount, safeArea, signal, Text, View } from "nsh";
import { Button, MenuButton } from "nsh/base";
import { setLocale } from "nsh/i18n";
import { WorkGrid } from "../../work-grid";

mount(() => {
  const sample = (id: number) => ({
    id: String(id), kind: "artwork", title: "作品 " + id, author: id % 5 ? "样本" : "样本乙", article: null, cover: null,
    animated: id === 1, pageCount: id === 1 ? 4 : 1, authorAvatar: null, bookmarked: id === 2, isR18: false, isAi: id === 1,
    bookmarks: id, published: id % 2 ? "2025-01-01T01:00:00+02:00" : "2025-01-01T00:00:00Z",
    ratio: id % 2 ? 0.5 : 2.5,
  });
  const items = signal(Array.from({ length: 100 }, (_, i) => sample(i + 1)));
  const chosen = signal("");
  const blocked = signal(false);
  const multi = signal(false), selected = signal<string[]>([]);
  const nextPages = signal(0), refreshes = signal(0);
  function append(count: number) {
    const old = items();
    items.set([...old, ...Array.from({length: count}, (_, i) => sample(old.length + i + 1))]);
  }
  return <View class="flex-1" style={{paddingTop:safeArea().top,paddingBottom:safeArea().bottom}}>
    <MenuButton accessibilityLabel="Fixture language" items={["en", "fr", "ru", "zh"].map(id => ({ id, label: id }))}
      onSelect={({id}) => setLocale(id)}><Text>Fixture language</Text></MenuButton>
    <View class="flex-row gap-2">
      <Button class="min-h-11" onPress={() => append(1)}><Text>追加一件</Text></Button>
      <Button class="min-h-11" onPress={() => append(20)}><Text>追加下一页</Text></Button>
      <Button class="min-h-11" onPress={() => blocked.set(!blocked())}><Text>{blocked() ? "解除屏蔽" : "屏蔽样本乙"}</Text></Button>
      <Button testID="fixture-select" class="min-h-11" onPress={() => multi.set(!multi())}><Text>多选</Text></Button>
    </View>
    <Text>{chosen()}</Text>
    <Text>{`pages:${nextPages()} refreshes:${refreshes()}`}</Text>
    <WorkGrid items={blocked() ? items().filter(card => card.author !== "样本乙") : items()}
      press={card => {
        if (!multi()) { chosen.set("已选 " + card.id); return; }
        const key = card.kind + ":" + card.id;
        selected.set(selected().includes(key) ? selected().filter(value => value !== key) : [...selected(), key]);
      }} selected={selected()} multi={multi()}
      onEndReached={nextPages() === 0 ? () => { nextPages.set(1); append(20); } : undefined}
      onRefresh={() => refreshes.set(refreshes() + 1)} />
  </View>;
});
