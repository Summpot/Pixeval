import { mount, safeArea, signal, Text, View } from "nsh";
import { followSystemPalette } from "./system-theme";
import { AppButton } from "./ui/button";
import { ProgressBar, SettingSwitchRow } from "./ui/controls";
import { TextField } from "./ui/input";
import { Card } from "./ui/surface";

// Keep this isolated entry beside nsh.json so NSH packages the production palette and Android library.
mount(() => {
  followSystemPalette();
  const enabled = signal(false);
  const saved = signal(false);
  const folder = signal("Folder sample");
  return <View class="flex-1 bg-background px-4" style={{ paddingTop: safeArea().top + 16 }}>
    <Text class="mb-4 text-lg font-semibold text-foreground">Surface preview</Text>
    <Card>
      <View class="gap-4 p-2">
        <Text class="text-base text-card-foreground">Card sample</Text>
        <AppButton testID="preview-button" variant="primary" label={saved() ? "Saved sample" : "Apply sample"}
          onPress={() => saved.set(!saved())} />
        <TextField testID="preview-field" label="Sample field" accessibilityLabel="Sample folder"
          value={folder()} onChange={({ value }) => folder.set(value)} />
        <SettingSwitchRow testID="preview-switch" label="Sample setting" checked={enabled()} onChange={enabled.set} />
        <ProgressBar testID="preview-progress" label="Sample progress" value={enabled() ? 70 : 30} />
        <Text class="text-sm text-muted-foreground">{enabled() ? "Seventy percent" : "Thirty percent"}</Text>
      </View>
    </Card>
  </View>;
});
