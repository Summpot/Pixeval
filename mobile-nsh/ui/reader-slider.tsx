import { split, View } from "nsh";
import { Slider, type SliderProps } from "nsh/base";

type ReaderSliderProps = Pick<SliderProps, "testID" | "accessibilityLabel" | "accessibilityValue" |
  "disabled" | "step" | "onChange" | "onChangeEnd"> & {
  min: number; max: number; value: number; class?: string; onDarkCanvas?: boolean;
};

export function ReaderSlider(props: ReaderSliderProps) {
  const [look, slider] = split(props, ["class", "onDarkCanvas"]);
  const railHeight = () => look.onDarkCanvas ? 4 : 8;
  const railTop = () => (44 - railHeight()) / 2;
  const fill = () => look.onDarkCanvas ? "bg-white" : "bg-primary";
  const thumbInset = () => {
    const fraction = (slider.value - slider.min) / (slider.max - slider.min || 1);
    return 22 - 44 * Math.max(0, Math.min(1, fraction));
  };
  // Android bounds the native adjustable to its indicator. Keep that whole
  // ancestor 44dp high, and the focus box inside it even at either endpoint.
  // The dot can move 12dp within its hit box while remaining fully visible.
  const dotInset = () => -Math.max(-12, Math.min(12, thumbInset()));
  return <View class={`h-11 justify-center ${look.class ?? ""}`}>
    <View class={`absolute left-2 right-2 rounded-full ${look.onDarkCanvas ? "bg-slate-500" : "bg-muted"}`}
      style={{ top: railTop(), height: railHeight(), pointerEvents: "none" }} importantForAccessibility="no" />
    <Slider {...slider} class="h-11 justify-center" trackClass="h-11 justify-center px-2"
      indicatorClass="h-11 bg-transparent" rangeClass={`rounded-full ${fill()}`}
      rangeStyle={{ top: railTop(), bottom: railTop() }}
      thumbClass="size-11 bg-transparent"
      thumbStyle={{ marginStart: thumbInset(), marginEnd: -thumbInset() }}
      renderThumb={() => <View class="flex-row items-center justify-center">
        <View class={`size-5 rounded-full ${fill()}`} style={{ marginStart: dotInset(), marginEnd: -dotInset() }} />
      </View>} />
  </View>;
}
