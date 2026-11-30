import { cleanup, platform, setColorScheme, setTheme } from "nsh";
import { MobileSession } from "pixeval/reader";

/** Keep the Android activity chrome and the NSH content in the same appearance. */
export function followSystemPalette() {
  if (platform.os !== "android") return;
  let applied = "";
  const stop = MobileSession.observeAppearance(({dark, tones}) => {
    setColorScheme(dark ? "dark" : "light");
    const palette = tones.join();
    if (applied === palette) return;
    applied = palette;
    if (!tones.length) {
      setTheme(null);
      return;
    }
    const [white, light, pale, primary, deep, darkest] = tones;
    setTheme({ cssVars: {
      light: { primary, "primary-foreground": white, accent: light, "accent-foreground": darkest, ring: primary },
      dark: { primary: pale, "primary-foreground": deep, accent: deep, "accent-foreground": light, ring: pale },
    } });
  });
  cleanup(stop);
}
