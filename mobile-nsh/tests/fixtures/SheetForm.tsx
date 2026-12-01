import { mount, signal, Text, View } from "nsh";
import { AppButton } from "../../ui/button";
import { SegmentedControl, SettingSwitchRow } from "../../ui/controls";
import { BottomSheet, PickerTrigger } from "../../ui/sheet";

mount(() => {
  const visible = signal(false);
  const saved = signal(false);
  const draft = signal(false);
  const layout = signal<"grid" | "list">("grid");
  function edit() {
    draft.set(saved());
    visible.set(true);
  }
  return <View class="flex-1 bg-background">
    <SegmentedControl value={layout()} options={[{value: "grid", label: "Grid"}, {value: "list", label: "List"}]}
      onChange={value => layout.set(value)} />
    <Text>{layout() === "grid" ? "Grid view" : "List view"}</Text>
    <Text>{saved() ? "Saved on" : "Saved off"}</Text>
    <PickerTrigger label="Edit" onPress={edit} />
    <BottomSheet open={visible()} title="Preferences" onOpenChange={open => visible.set(open)}>
      <SettingSwitchRow label="Enable previews" checked={draft()} onChange={value => draft.set(value)} />
      <Text>{draft() ? "Draft on" : "Draft off"}</Text>
      <AppButton label="Apply" onPress={() => { saved.set(draft()); visible.set(false); }} />
    </BottomSheet>
  </View>;
});
