import { Scroll, View } from "nsh";
import { t } from "nsh/i18n";
import { AppButton } from "./ui/button";
import { GroupedList, ListRow, SectionHeader, type TabScrollProps } from "./ui/surface";
import type { IconName } from "./ui/icon";

interface Destination {
  page: string;
  title: Parameters<typeof t>[0];
  icon: IconName;
  testID?: string;
}

const downloads: Destination[] = [
  { page: "Queue", title: "shell.Queue", icon: "download", testID: "library-ordinary-queue" },
  { page: "Subscriptions", title: "shell.Subscriptions", icon: "refresh" },
];
const library: Destination[] = [
  { page: "LocalFeed", title: "shell.LocalFeed", icon: "grid" },
  { page: "Illustrations", title: "shell.Illustrations", icon: "image" },
  { page: "Books", title: "shell.Books", icon: "library" },
];
const files: Destination[] = [
  { page: "OpenComic", title: "shell.OpenComic", icon: "layers" },
  { page: "OpenNovel", title: "shell.OpenNovel", icon: "book" },
  { page: "OpenAnimation", title: "shell.OpenAnimation", icon: "play" },
];
const preferences: Destination[] = [
  { page: "DownloadSettings", title: "shell.DownloadSettings", icon: "download" },
  { page: "BlockedUsers", title: "shell.BlockedUsers", icon: "users" },
  { page: "EditNavigation", title: "navigation.Edit", icon: "menu" },
  { page: "EditHome", title: "shell.EditCards", icon: "home" },
];
const data: Destination[] = [
  { page: "ApiSettings", title: "shell.Api", icon: "link" },
  { page: "Cache", title: "shell.Cache", icon: "image" },
  { page: "Transfer", title: "shell.Transfer", icon: "copy" },
];
const help: Destination[] = [
  { page: "Help", title: "shell.Help", icon: "book" },
  { page: "About", title: "shell.About", icon: "info" },
];

type CenterProps = { go: (page: string) => void; scroll?: TabScrollProps };

function Destinations(props: CenterProps & { title: string; rows: Destination[] }) {
  return <View class="gap-2">
    <SectionHeader title={props.title} />
    <GroupedList>
      <Each of={props.rows} key={row => row.page}>{(row, index) =>
        <ListRow title={t(row().title)} icon={row().icon} testID={row().testID ?? `hub-${row().page}`}
          divider={index() < props.rows.length - 1} onPress={() => props.go(row().page)} />
      }</Each>
    </GroupedList>
  </View>;
}

export function DownloadCenter(props: CenterProps) {
  return <Scroll {...(props.scroll ?? {})} testID="download-center" class="flex-1 bg-background" contentClass="gap-5 p-4">
    <Destinations go={props.go} title={t("hub.Transfers")} rows={downloads} />
    <Destinations go={props.go} title={t("shell.DownloadedWorks")} rows={library} />
    <View testID="library-open-files" class="gap-2">
      <SectionHeader title={t("hub.OpenFile")}/>
      <View class="flex-row gap-2">
        <Each of={files} key={entry => entry.page}>{entry =>
          <AppButton class="flex-1 flex-col min-h-20 px-2 py-3" variant="tonal" icon={entry().icon}
            testID={`hub-${entry().page}`} label={t(entry().title)} onPress={() => props.go(entry().page)}/>
        }</Each>
      </View>
    </View>
  </Scroll>;
}

export function SettingsCenter(props: CenterProps) {
  return <Scroll {...(props.scroll ?? {})} testID="settings-center" class="flex-1 bg-background" contentClass="gap-5 p-4">
    <Destinations go={props.go} title={t("hub.Preferences")} rows={preferences} />
    <Destinations go={props.go} title={t("hub.NetworkData")} rows={data} />
    <Destinations go={props.go} title={t("hub.Support")} rows={help} />
  </Scroll>;
}
