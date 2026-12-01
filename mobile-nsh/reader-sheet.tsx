import { t } from "nsh/i18n";
import { type JSX, Overlay, safeArea, View } from "nsh";
import { Sheet } from "nsh/base";

export function ReaderSheet(props: {
  open: boolean; inline: boolean; change: (value: boolean) => void; closed?: () => void;
  name: string; padding: number; fullScreen?: boolean; children?: JSX.Element;
}) {
  function close() { props.change(false); }
  return <>
    <If when={props.inline && props.open}>
      <Overlay class="inset-0 justify-end" onCancel={close}>
        <If when={!props.fullScreen}><View role="button" focusable class="absolute inset-0" style={{ backgroundColor: "rgba(0,0,0,0.42)" }}
          accessibilityLabel={t("reader.ClosePanel", {name: props.name})} onPress={close} /></If>
        <View class={props.fullScreen ? "flex-1 bg-background" : "rounded-t-2xl bg-background"} accessibilityLabel={props.name}
          style={{ paddingHorizontal: props.padding, paddingTop: props.fullScreen ? safeArea().top : 0, paddingBottom: safeArea().bottom + 4 }}>
          <If when={!props.fullScreen}><View class="h-6 items-center justify-center" onPanEnd={({ translation, cancelled }) => {
            if (!cancelled && translation.y > 32 && translation.y > Math.abs(translation.x)) close();
          }}><View class="h-1 w-10 rounded-full bg-muted" /></View></If>
          {props.children}
        </View>
      </Overlay>
    </If>
    <If when={!props.inline}><Sheet open={props.open} onOpenChange={({ open }) => props.change(open)} closeOnSwipe
    onClose={() => props.closed?.()} accessibilityLabel={props.name}
    backdropClass="bg-scrim" popupClass="rounded-t-2xl bg-background"
    popupStyle={{ paddingHorizontal: props.padding, paddingBottom: safeArea().bottom + 4 }}>
    {props.children}
    </Sheet></If>
  </>;
}
