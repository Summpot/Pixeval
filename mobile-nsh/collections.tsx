import { t } from "nsh/i18n";
import { signal, Text, View } from "nsh";
import { Button, MenuButton } from "nsh/base";
import type { LinkTarget } from "./pixiv-links";

const names = {
  recommended: "navigation.UserRecommended", illustrations: "discovery.PostsIllust", manga: "discovery.PostsManga", novels: "discovery.PostsNovels",
  "bookmarked-art": "discovery.BookmarkedArt", "bookmarked-novels": "discovery.BookmarkedNovels",
  following: "discovery.PublicFollowing", "private-following": "discovery.PrivateFollowing", followers: "discovery.Followers", friends: "navigation.UserMyPixiv",
  "related-users": "discovery.RelatedUsers", "related-art": "home.WorkRelated", "related-novels": "discovery.RelatedNovels",
  "manga-series": "discovery.SeriesManga", "novel-series": "discovery.SeriesNovels",
  "watching-manga": "discovery.WatchedManga", "watching-novels": "discovery.WatchedNovels",
  "spotlight-all": "discovery.AllFeatures", "spotlight-spotlight": "discovery.Featured", "spotlight-tutorial": "discovery.Tutorials", "spotlight-inspiration": "discovery.Inspiration",
} as const;
export type Collection = {source: keyof typeof names; id: string};
export const collectionTitle = (source: Collection["source"]) => t(names[source]);

export function Biography(props: {text: string}) {
  const expanded = signal(false);
  const long = props.text.length > 80 || props.text.split(/\r?\n/).length > 3;
  return <View><Text style={{numberOfLines: long && !expanded() ? 3 : 0}}>{props.text}</Text>
    <If when={long}><Button class="min-h-11 justify-center" onPress={() => expanded.set(!expanded())}>
      <Text>{expanded() ? t("discovery.CollapseBio") : t("discovery.ExpandBio")}</Text></Button></If>
  </View>;
}

export function CollectionLinks(props: {target: LinkTarget; uid: string; open: (value: Collection) => void}) {
  const {kind, id} = props.target;
  const artist: Collection["source"][] = ["illustrations", "manga", "novels", "bookmarked-art", "bookmarked-novels",
    "following", ...(id === props.uid ? ["private-following", "watching-manga", "watching-novels"] as const : []), "followers", "friends", "related-users"];
  const entries: Collection["source"][] = kind === "user" ? artist : kind === "novel" ? ["related-novels"] :
    kind === "artwork" ? ["related-art"] : kind === "novel-series" ? ["novel-series"] : kind === "manga-series" ? ["manga-series"] : [];
  if (entries.length === 1) return <Button class="min-h-11 justify-center" onPress={() => props.open({source:entries[0], id})}>
    <Text>{collectionTitle(entries[0])}</Text></Button>;
  return <If when={entries.length}><MenuButton accessibilityLabel={t("discovery.Lists")} class="min-h-11 justify-center"
    items={entries.map(source => ({id:source,label:collectionTitle(source)}))}
    onSelect={({id:source}) => { const selected = entries.find(key => key === source); if (selected) props.open({source:selected,id}); }}>
    <Text>{t("discovery.PostsLinks")}</Text>
  </MenuButton></If>;
}
