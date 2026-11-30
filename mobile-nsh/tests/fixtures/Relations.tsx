import { cleanup, mount, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { RelationControls, onBookmarkChange } from "../../relations";

mount(() => {
  const editor = signal(false), mode = signal("accept"), pending = signal(false);
  const writes = signal(0), refreshes = signal(0), summary = signal("未收藏");
  let server = { active: false, private: false, tags: [] as string[] };
  let deliver: (() => void) | undefined;
  cleanup(onBookmarkChange(() => {
    refreshes.set(refreshes() + 1);
    summary.set(server.active ? (server.private ? "私密" : "公开") + " · " + server.tags.join(",") : "未收藏");
  }));
  return <View>
    <Text>{`列表：${summary()}；写入 ${writes()}；刷新 ${refreshes()}`}</Text>
    <Button onPress={() => editor.set(!editor())}><Text>{editor() ? "返回列表" : "打开详情"}</Text></Button>
    <Button onPress={() => mode.set("reject")}><Text>拒绝更改</Text></Button>
    <Button onPress={() => mode.set("lose")}><Text>丢失回执</Text></Button>
    <If when={pending()}><Button onPress={() => deliver?.()}><Text>结束请求</Text></Button></If>
    <If when={editor()}><RelationControls user={false} read={async () => ({ ...server, tags: [...server.tags] })}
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
