import { t } from "nsh/i18n";
import { signal, Text, View } from "nsh";
import { AppButton } from "./ui/button";
import { GroupedList, ListRow, SectionHeader } from "./ui/surface";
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
  const long = () => props.text.length > 80 || props.text.split(/\r?\n/).length > 3;
  return <View class="gap-1">
    <Text class="text-base text-card-foreground" style={{numberOfLines: long() && !expanded() ? 3 : 0}}>{props.text}</Text>
    <If when={long()}><AppButton icon={expanded() ? "minus" : "chevron-down"} variant="ghost"
      label={expanded() ? t("discovery.CollapseBio") : t("discovery.ExpandBio")}
      onPress={() => expanded.set(!expanded())} /></If>
  </View>;
}

export function CollectionLinks(props: {target: LinkTarget; uid: string; open: (value: Collection) => void}) {
  type Source = Collection["source"];
  const group = (title: string, sources: Source[]) => ({ title, sources });
  function groups() {
    const {kind, id} = props.target;
    if (kind === "user") {
      const own = id === props.uid;
      return [
        group(t("relations.Posts"), ["illustrations", "manga", "novels"]),
        group(t("subscriptions.Bookmarks"), ["bookmarked-art", "bookmarked-novels"]),
        group(t("relations.Connections"), ["following", ...(own ? ["private-following"] as const : []), "followers", "friends", "related-users"]),
        ...(own ? [group(t("relations.FollowedSeries"), ["watching-manga", "watching-novels"])] : []),
      ];
    }
    const source = ({artwork: "related-art", novel: "related-novels", "novel-series": "novel-series", "manga-series": "manga-series"} as Record<string, Source | undefined>)[kind];
    return source ? [group("", [source])] : [];
  }
  return <View class="gap-3">
    <Each of={groups()} key={entry => entry.sources[0]}>{entry => <View class="gap-1">
      <If when={entry().title}><SectionHeader title={entry().title} /></If>
      <GroupedList><Each of={entry().sources} key={source => source}>{(source, index) =>
        <ListRow testID={"collection-" + source()} title={collectionTitle(source())}
          divider={index() < entry().sources.length - 1}
          onPress={() => props.open({ source: source(), id: props.target.id })} />
      }</Each></GroupedList>
    </View>}</Each>
  </View>;
}
