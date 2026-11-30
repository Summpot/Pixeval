import { cleanup, mount, signal, Text, View } from "nsh";
import { Button, MenuButton } from "nsh/base";
import { setLocale } from "nsh/i18n";
import { RelationControls, onBookmarkChange, workFilterChanges } from "../../relations";
import { BulkWorks } from "../../bulk-works";
import { DetailBlockMenu } from "../../work-filter";

mount(() => {
  const editor = signal(false), mode = signal("accept"), pending = signal(false);
  const user = signal(false), bulk = signal(false), selected = signal<string[]>([]);
  const blockMenu = signal(false), blocked = signal(""), ruleReads = signal(0);
  cleanup(workFilterChanges.subscribe(() => ruleReads.set(ruleReads() + 1)));
  const writes = signal(0), refreshes = signal(0), summary = signal("未收藏");
  let server = { active: false, private: false, tags: [] as string[] };
  let deliver: (() => void) | undefined;
  cleanup(onBookmarkChange(() => {
    refreshes.set(refreshes() + 1);
    summary.set(server.active ? (server.private ? "私密" : "公开") + " · " + server.tags.join(",") : "未收藏");
  }));
  return <View>
    <Button onPress={() => blockMenu.set(!blockMenu())}><Text>Detail filter fixture</Text></Button>
    <If when={blockMenu()}><Text>{`Block ${blocked()} · Reads ${ruleReads()}`}</Text>
      <DetailBlockMenu author="9007199254740993" tags={["海边"]} block={async (isAuthor, value) => {
        blocked.set((isAuthor ? "author:" : "tag:") + value);
      }} /></If>
    <MenuButton accessibilityLabel="Fixture language" items={["en", "fr", "ru", "zh"].map(id => ({ id, label: id }))}
      onSelect={({id}) => setLocale(id)}><Text>Fixture language</Text></MenuButton>
    <If when={!editor() && !bulk()}><Button onPress={() => { user.set(true); editor.set(true); }}><Text>Author fixture</Text></Button>
      <Button onPress={() => bulk.set(true)}><Text>Batch fixture</Text></Button></If>
    <If when={bulk()}><BulkWorks uid="" items={[{kind:"artwork", id:"1"}, {kind:"novel", id:"2"}]}
      selected={selected()} select={keys => selected.set(keys)} lock={() => {}} changed={() => {}} exit={() => bulk.set(false)} /></If>
    <Text>{`列表：${summary()}；写入 ${writes()}；刷新 ${refreshes()}`}</Text>
    <Button onPress={() => { user.set(false); editor.set(!editor()); }}><Text>{editor() ? "返回列表" : "打开详情"}</Text></Button>
    <Button onPress={() => mode.set("reject")}><Text>拒绝更改</Text></Button>
    <Button onPress={() => mode.set("lose")}><Text>丢失回执</Text></Button>
    <If when={pending()}><Button onPress={() => deliver?.()}><Text>结束请求</Text></Button></If>
    <If when={editor()}><RelationControls user={user()} read={async () => ({ ...server, tags: [...server.tags] })}
      write={value => new Promise<void>((resolve, reject) => {
        writes.set(writes() + 1);
        const outcome = mode();
        if (outcome !== "reject") server = value;
        if (outcome === "accept") { resolve(); return; }
        pending.set(true);
        deliver = () => {
          deliver = undefined; pending.set(false);
          reject(new Error(outcome === "reject" ? "403" : "响应丢失"));
        };
      })} /></If>
  </View>;
});
