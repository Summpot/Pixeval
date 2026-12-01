import { type JSX, safeArea, signal, Text, View } from "nsh";
import { t } from "nsh/i18n";
import { AppButton } from "./ui/button";
import { Icon, type IconName } from "./ui/icon";
import { BottomSheet } from "./ui/sheet";
import { PagePicker } from "./page-picker";

export const readerBarColor = "rgba(12,16,22,0.78)";

export function ReaderAction(props: {id: string; icon: IconName; label: string; press: () => void; disabled?: boolean}) {
  return <AppButton variant="ghost" size="sm" testID={props.id} disabled={props.disabled}
    accessibilityLabel={props.label} onPress={props.press}>
    <Icon name={props.icon} size={22} color="white"/>
  </AppButton>;
}

type Mode = {label: string; choose: () => void; icon: IconName; disabled?: boolean};

export function ReaderFrame(props: {
  title: string; author?: string; close?: () => void; tools: boolean;
  page: number; total: number; move: (page: number) => void; prevLabel: string; nextLabel: string;
  thumbnail?: (page: number) => JSX.Element; modes: Mode[]; more: () => void;
  error?: string; resized: (width: number, height: number) => void; share: JSX.Element; children: JSX.Element;
}) {
  const sheet = signal<"mode" | "share" | null>(null);
  return <View class="flex-1 bg-black">
    <View testID="reader-canvas" class="absolute inset-0 bg-black"
      onLayout={({bounds}) => props.resized(bounds.size.width, bounds.size.height)}>
      {props.children}
    </View>
    <If when={props.tools}>
      <View testID="reader-toolbar-top" class="absolute top-0 left-0 right-0 flex-row items-center px-2"
        style={{backgroundColor:readerBarColor, paddingTop:safeArea().top}}>
        <If when={props.close}><ReaderAction id="reader-back" icon="back" label={t("readerUi.Back")} press={() => props.close?.()}/></If>
        <View class="flex-1 min-h-11 justify-center px-1">
          <Text class="truncate text-base font-semibold text-white">{props.title}</Text>
          <If when={props.author}><Text class="truncate text-xs text-white">{props.author}</Text></If>
        </View>
        <If when={props.total > 1}>
          <ReaderAction id="reader-previous" icon="back" label={props.prevLabel}
            disabled={props.page <= 0} press={() => props.move(props.page - 1)}/>
          <ReaderAction id="reader-next" icon="chevron-right" label={props.nextLabel}
            disabled={props.page + 1 >= props.total} press={() => props.move(props.page + 1)}/>
        </If>
      </View>
      <View testID="reader-toolbar-bottom" class="absolute bottom-0 left-0 right-0 px-3"
        style={{backgroundColor:readerBarColor, paddingBottom:safeArea().bottom}}>
        <If when={props.error}><Text class="text-sm text-white" accessibilityLiveRegion="polite">{props.error}</Text></If>
        <View class="min-h-12 flex-row items-center justify-between">
          <PagePicker page={props.page} total={props.total} choose={props.move} thumbnail={props.thumbnail}/>
          <ReaderAction id="reader-mode" icon="layers" label={t("readerUi.Mode")} press={() => sheet.set("mode")}/>
          <ReaderAction id="reader-share" icon="share" label={t("readerUi.Share")} press={() => sheet.set("share")}/>
          <ReaderAction id="reader-more" icon="more" label={t("gallery.ReaderSettings")} press={props.more}/>
        </View>
      </View>
    </If>
    <BottomSheet testID="reader-mode-sheet" open={sheet() === "mode"} title={t("readerUi.Mode")}
      onOpenChange={open => { if (!open) sheet.set(null); }}>
      <Each of={props.modes}>{mode =>
        <AppButton icon={mode().icon} label={mode().label} disabled={mode().disabled}
          onPress={() => { sheet.set(null); mode().choose(); }}/>
      }</Each>
    </BottomSheet>
    <BottomSheet testID="reader-share-sheet" open={sheet() === "share"} title={t("readerUi.Share")}
      onOpenChange={open => { if (!open) sheet.set(null); }}>
      {props.share}
    </BottomSheet>
  </View>;
}

export function OrientationActions(props: {mirrored: boolean; rotate: () => void; mirror: () => void; reset: () => void}) {
  return <View class="gap-2">
    <Text role="header" class="font-semibold text-card-foreground">{t("gallery.Orientation")}</Text>
    <AppButton testID="reader-rotate" icon="rotate" label={t("gallery.Rotate")} onPress={props.rotate}/>
    <AppButton testID="reader-mirror" icon="expand" label={t("gallery.Mirror")} selected={props.mirrored} onPress={props.mirror}/>
    <AppButton testID="reader-reset" icon="refresh" label={t("gallery.Reset")} onPress={props.reset}/>
  </View>;
}
