import { Text, View } from "nsh";
import { t } from "nsh/i18n";
import { AppButton } from "./ui/button";
import { Card, GroupedList, DestinationRow, SectionHeader } from "./ui/surface";
import { type IconName } from "./ui/icon";

export function GuestHome(props: { go: (page: string) => void }) {
  function tile(page: string, id: string, icon: IconName, label: string) {
    return <AppButton testID={id} variant="tonal" icon={icon} label={label}
      class="flex-1 flex-col min-h-20 px-2 py-3" onPress={() => props.go(page)}/>;
  }
  return <View testID="home-guest" class="gap-5">
    <Card testID="home-welcome">
      <SectionHeader title={t("homeUi.Welcome")}/>
      <Text class="text-card-foreground">{t("homeUi.WelcomeBody")}</Text>
      <AppButton testID="home-browser-login" variant="primary" icon="user" label={t("account.Browser")}
        onPress={() => props.go("BrowserLogin")}/>
      <AppButton testID="home-token-login" variant="outline" label={t("account.Token")}
        onPress={() => props.go("TokenLogin")}/>
    </Card>
    <View testID="home-offline" class="gap-2">
      <SectionHeader title={t("homeUi.Offline")}/>
      <View class="flex-row gap-2">
        {tile("Download", "home-download", "download", t("homeUi.Downloads"))}
        {tile("LocalFeed", "home-local-feed", "grid", t("shell.LocalFeed"))}
      </View>
      <View class="flex-row gap-2">
        {tile("Illustrations", "home-illustrations", "image", t("shell.Illustrations"))}
        {tile("Books", "home-books", "book", t("shell.Books"))}
      </View>
    </View>
    <View class="gap-2">
      <SectionHeader title={t("homeUi.Tools")}/>
      <GroupedList testID="home-tools">
        <DestinationRow testID="home-open-link" icon="link" title={t("shell.OpenLink")} onPress={() => props.go("OpenLink")}/>
        <DestinationRow testID="home-image-search" icon="search" title={t("shell.ImageSearch")} onPress={() => props.go("ImageSearch")}/>
        <DestinationRow testID="home-settings" icon="settings" title={t("navigation.Settings")} onPress={() => props.go("Settings")} divider={false}/>
      </GroupedList>
    </View>
  </View>;
}
