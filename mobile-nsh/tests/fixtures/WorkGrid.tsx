import { mount, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { WorkGrid } from "../../work-grid";

mount(() => {
  const sample = (id: number) => ({
    id: String(id), kind: "artwork", title: "作品 " + id, author: "样本", article: null, cover: null,
    bookmarks: id, published: id % 2 ? "2025-01-01T01:00:00+02:00" : "2025-01-01T00:00:00Z",
    ratio: id % 2 ? 0.5 : 2.5,
  });
  const items = signal(Array.from({ length: 100 }, (_, i) => sample(i + 1)));
  const chosen = signal("");
  return <View class="flex-1">
    <Button onPress={() => items.set([...items(), sample(items().length + 1)])}><Text>追加一件</Text></Button>
    <Text>{chosen()}</Text>
    <WorkGrid items={items()} press={card => chosen.set("已选 " + card.id)} selected={[]} multi={false} />
  </View>;
});
