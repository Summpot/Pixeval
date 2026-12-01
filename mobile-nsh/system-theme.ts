import { cleanup, platform, setColorScheme, setTheme } from "nsh";
import { MobileSession } from "pixeval/reader";
import config from "./nsh.json";

/** Keep the Android activity chrome and the NSH content in the same appearance. */
export function followSystemPalette() {
  if (platform.os !== "android") return;
  let applied: string | undefined;
  const stop = MobileSession.observeAppearance(({dark, tones}) => {
    setColorScheme(dark ? "dark" : "light");
    const palette = tones.join();
    if (applied === palette) return;
    applied = palette;
    if (tones.length !== 18) {
      setTheme(null);
      return;
    }
    const [white, light, pale, primary, deep, darkest,
      paper, nearWhite, softGrey, charcoal, ink, black,
      field, secondary, midLight, mid, midDark, deepField] = tones;
    // setTheme replaces the app palette. Retain the static status colors and radius.
    const base = config.theme.cssVars;
    setTheme({ cssVars: {
      theme: base.theme,
      light: {
        ...base.light, primary, "primary-foreground": white, accent: light, "accent-foreground": darkest, ring: primary,
        background: nearWhite, foreground: ink, card: paper, "card-foreground": ink,
        muted: softGrey, "muted-foreground": midDark, field, secondary, "secondary-foreground": charcoal,
        border: midDark, input: midDark,
      },
      dark: {
        ...base.dark, primary: pale, "primary-foreground": deep, accent: deep, "accent-foreground": light, ring: pale,
        background: black, foreground: nearWhite, card: ink, "card-foreground": nearWhite,
        muted: charcoal, "muted-foreground": secondary, field: deepField, secondary: deepField,
        "secondary-foreground": nearWhite, border: mid, input: midLight,
      },
    } });
  });
  cleanup(stop);
}
