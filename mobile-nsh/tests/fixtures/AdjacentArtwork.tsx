import {mount, signal, Text, View} from "nsh";
import {createNavStack, NavStack} from "nsh/base";
import {OnlinePageReader} from "../../reader";

mount(() => {
  const changed = signal("未切换");
  const first = {id:"9007199254740994", title:"山", pages:3};
  const next = {id:"9007199254740993", title:"海", pages:2};
  let calls = 0;
  const nav = createNavStack([{name:"reader"}]);
  return <View class="flex-1">
    <Text>{changed()}</Text>
    <NavStack state={nav} style={{flex:1}}>{() => <OnlinePageReader book={first} start={2} flow={{uid:"35", items:[first, next]}}
      open={async (uid, id) => {
        if (++calls === 1) throw new Error("请求暂时失败");
        if (uid !== "35" || id !== next.id) throw new Error("账号或作品不匹配");
        return {title:next.title, pages:next.pages, animation:null};
      }}
      changed={book => changed.set(`缩略图 · ${book.id} · ${book.pages}`)} />}</NavStack>
  </View>;
});
