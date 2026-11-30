import { mount, signal, Text, View } from "nsh";
import { Button, MenuButton } from "nsh/base";
import { setLocale } from "nsh/i18n";
import { CommentEditor } from "../../comment-composer";

mount(() => {
  const open = signal(false), writes = signal(0), reads = signal(0), listed = signal("");
  let draft = "", published = "", uncertain = false;
  const reply = signal<(() => void) | null>(null);
  return <View>
    <MenuButton accessibilityLabel="Fixture language" items={["en", "fr", "ru", "zh"].map(id => ({id, label:id}))}
      onSelect={({id}) => setLocale(id)}><Text>Fixture language</Text></MenuButton>
    <Text>{`List ${listed()} · Writes ${writes()} · Reads ${reads()}`}</Text>
    <Button onPress={() => open.set(!open())}><Text>{open() ? "Close editor fixture" : "Open editor fixture"}</Text></Button>
    <If when={reply()}><Button onPress={() => reply()?.()}><Text>Lose reply</Text></Button></If>
    <If when={open()}><CommentEditor draftKey="fixture/thread" read={async () => draft}
      save={async text => { draft = text; }} pending={async () => uncertain}
      send={text => new Promise<void>((_, reject) => {
        writes.set(writes() + 1); published = text; uncertain = true;
        reply.set(() => { reply.set(null); reject(new Error("disconnected")); });
      })}
      acknowledge={async () => { uncertain = false; }}
      refresh={() => { reads.set(reads() + 1); listed.set(published); }} /></If>
  </View>;
});
