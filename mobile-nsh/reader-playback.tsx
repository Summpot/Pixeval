import { cleanup, effect, type JSX, lifecycle, signal, Text, View } from "nsh";
import { t } from "nsh/i18n";
import { AppButton } from "./ui/button";
import { SegmentedControl, NoticeBar } from "./ui/controls";
import { TextField } from "./ui/input";
import { BottomSheet } from "./ui/sheet";
import { Divider, SectionHeader } from "./ui/surface";

export function ReaderPlayback(props: {
  position: () => number;
  count: number;
  move: (to: number) => void;
  scope: string;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  children?: JSX.Element;
}) {
  const localOpen = signal(false), playing = signal(false), loop = signal(false);
  const seconds = signal("5"), first = signal("1"), last = signal(String(props.count));
  const message = signal("");
  let timer: ReturnType<typeof setTimeout> | undefined;
  let active = true;
  const isOpen = () => props.open ?? localOpen();
  function setOpen(value: boolean) {
    localOpen.set(value);
    props.onOpenChange?.(value);
  }
  function stop() {
    clearTimeout(timer);
    timer = undefined;
    playing.set(false);
  }
  cleanup(() => { active = false; stop(); });
  effect(() => { if (lifecycle() !== "active") stop(); });

  function tick() {
    if (!active || !playing() || lifecycle() !== "active") { stop(); return; }
    const next = props.position() + 1, limit = Number(last());
    if (next >= limit && !loop()) {
      stop();
      message.set(t("gallery.Ended"));
      return;
    }
    const begin = Number(first()) - 1;
    props.move(next >= limit || next < begin ? begin : next);
    timer = setTimeout(tick, Number(seconds()) * 1000);
  }
  function start() {
    const delay = Number(seconds()), from = Number(first()), to = Number(last());
    if (!Number.isInteger(delay) || delay < 1 || delay > 3600) { message.set(t("gallery.DelayError")); return; }
    if (!Number.isInteger(from) || !Number.isInteger(to) || from < 1 || to > props.count || from >= to) {
      message.set(t("gallery.RangeError"));
      return;
    }
    if (props.position() < from - 1 || props.position() >= to || (!loop() && props.position() === to - 1)) props.move(from - 1);
    clearTimeout(timer);
    message.set("");
    playing.set(true);
    setOpen(false);
    timer = setTimeout(tick, delay * 1000);
  }

  return <>
    <If when={props.open === undefined}><AppButton variant="tonal" icon="settings" label={t("gallery.ReaderSettings")}
      onPress={() => setOpen(true)} /></If>
    <BottomSheet title={t("gallery.ReaderSettings")} testID="reader-settings-sheet" open={isOpen()} onOpenChange={setOpen}>
      {props.children}
      <If when={props.count > 1}>
        <Divider />
        <SectionHeader title={t("gallery.Autoplay")} subtitle={t("gallery.Range", {scope: props.scope})} />
        <If when={playing()} else={
          <View class="gap-3">
            <View class="flex-row gap-2">
              <TextField class="flex-1" label={t("gallery.StartAt")} keyboardType="number-pad"
                value={first()} onChange={({value}) => first.set(value)} />
              <TextField class="flex-1" label={t("gallery.EndAt")} keyboardType="number-pad"
                value={last()} onChange={({value}) => last.set(value)} />
            </View>
            <TextField testID="playback-seconds" label={t("gallery.Interval")} keyboardType="number-pad"
              value={seconds()} onChange={({value}) => seconds.set(value)} />
            <Text class="font-medium text-card-foreground">{t("gallery.Order")}</Text>
            <SegmentedControl accessibilityLabel={t("gallery.Order")} value={loop() ? "loop" : "once"}
              options={[{value:"once", label:t("gallery.Once")}, {value:"loop", label:t("gallery.Loop")}]}
              onChange={value => loop.set(value === "loop")} />
            <AppButton testID="playback-start" icon="play" variant="primary" label={t("gallery.Start")} onPress={start} />
          </View>
        }>
          <AppButton testID="playback-stop" icon="pause" variant="primary" label={t("gallery.Stop")}
            onPress={() => { stop(); message.set(t("gallery.Stopped")); }} />
        </If>
      </If>
      <If when={message()}><NoticeBar message={message()} /></If>
    </BottomSheet>
  </>;
}
