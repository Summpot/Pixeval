import { signal, Text, View } from "nsh";
import { Button, MenuButton } from "nsh/base";
import type { LinkTarget } from "./pixiv-links";

const names = {
  recommended: "推荐画师", illustrations: "投稿插画", manga: "投稿漫画", novels: "投稿小说",
  "bookmarked-art": "公开收藏的插画与漫画", "bookmarked-novels": "公开收藏的小说",
  following: "公开关注", "private-following": "私密关注", followers: "粉丝", friends: "好 P 友",
  "related-users": "相关用户", "related-art": "相关作品", "related-novels": "相关小说",
  "manga-series": "系列漫画", "novel-series": "系列小说",
  "watching-manga": "我追更的漫画", "watching-novels": "我追更的小说",
  "spotlight-all": "全部特辑", "spotlight-spotlight": "特辑精选", "spotlight-tutorial": "教程", "spotlight-inspiration": "灵感",
};
export type Collection = {source: keyof typeof names; id: string};
export const collectionTitle = (source: Collection["source"]) => names[source];

export function Biography(props: {text: string}) {
  const expanded = signal(false);
  const long = props.text.length > 80 || props.text.split(/\r?\n/).length > 3;
  return <View><Text style={{numberOfLines: long && !expanded() ? 3 : 0}}>{props.text}</Text>
    <If when={long}><Button class="min-h-11 justify-center" onPress={() => expanded.set(!expanded())}>
      <Text>{expanded() ? "收起简介" : "展开简介"}</Text></Button></If>
  </View>;
}

export function CollectionLinks(props: {target: LinkTarget; uid: string; open: (value: Collection) => void}) {
  const {kind, id} = props.target;
  const artist: Collection["source"][] = ["illustrations", "manga", "novels", "bookmarked-art", "bookmarked-novels",
    "following", ...(id === props.uid ? ["private-following", "watching-manga", "watching-novels"] as const : []), "followers", "friends", "related-users"];
  const entries: Collection["source"][] = kind === "user" ? artist : kind === "novel" ? ["related-novels"] :
    kind === "artwork" ? ["related-art"] : kind === "novel-series" ? ["novel-series"] : kind === "manga-series" ? ["manga-series"] : [];
  if (entries.length === 1) return <Button class="min-h-11 justify-center" onPress={() => props.open({source:entries[0], id})}>
    <Text>{names[entries[0]]}</Text></Button>;
  return <If when={entries.length}><MenuButton accessibilityLabel="浏览关联列表" class="min-h-11 justify-center"
    items={entries.map(source => ({id:source,label:names[source]}))}
    onSelect={({id:source}) => { const selected = entries.find(key => key === source); if (selected) props.open({source:selected,id}); }}>
    <Text>投稿、收藏与用户关系</Text>
  </MenuButton></If>;
}
