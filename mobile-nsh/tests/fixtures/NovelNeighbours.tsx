import {mount, signal, Text, View} from "nsh";
import {NovelNeighbours} from "../../novel-neighbours";

mount(() => {
  const chosen = signal("未切换");
  const entries = [
    {id:"list-next", label:"列表下一篇 · 夜", disabled:false, uid:"37", work:"9007199254740993", offline:true},
    {id:"series-previous", label:"系列上一篇 · 朝", disabled:false, uid:"37", work:"8", offline:false},
    {id:"series-next", label:"系列下一篇 · 不可阅读", disabled:true, uid:"37", work:"9", offline:false},
  ];
  return <View class="flex-1">
    <Text>{chosen()}</Text>
    <NovelNeighbours entries={entries} busy={false} choose={item => chosen.set(`${item.uid}/${item.work}/${item.offline}`)} />
  </View>;
});
