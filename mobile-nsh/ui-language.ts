import {setLocale} from "nsh/i18n";
import {MobileHelp} from "pixeval/reader";

let revision = 0;

export async function refreshLanguage() {
  const version = ++revision;
  try {
    const choice = await MobileHelp.languageChoice();
    if (version === revision) setLocale(choice || null);
  } catch {
    if (version === revision) setLocale(null);
  }
}
