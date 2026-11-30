import { type JSX, Overlay, safeArea, View } from "nsh";
import { Button, Sheet } from "nsh/base";

export function ReaderSheet(props: {
  open: boolean; inline: boolean; change: (value: boolean) => void; closed?: () => void;
  name: string; padding: number; children?: JSX.Element;
}) {
  function close() { props.change(false); }
  return <>
    <If when={props.inline && props.open}>
      <Overlay class="inset-0 justify-end" onCancel={close}>
        <Button class="absolute inset-0" style={{ backgroundColor: "rgba(0,0,0,0.42)" }}
          accessibilityLabel={"关闭" + props.name} onPress={close} />
        <View class="rounded-t-2xl bg-background" accessibilityLabel={props.name}
          style={{ paddingHorizontal: props.padding, paddingBottom: safeArea().bottom + 4 }}>
          <View class="h-6 items-center justify-center" onPanEnd={({ translation, cancelled }) => {
            if (!cancelled && translation.y > 32 && translation.y > Math.abs(translation.x)) close();
          }}><View class="h-1 w-10 rounded-full bg-muted" /></View>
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
