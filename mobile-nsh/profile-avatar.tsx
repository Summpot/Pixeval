import { View } from "nsh";
import { Avatar } from "nsh/base";
import { DiscoveryCover } from "pixeval/reader";

/** The initials remain visible if the account's image request fails. */
export function ProfileAvatar(props: { name: string; url?: string | null; size?: number; accessibilityLabel?: string }) {
  return <Avatar name={props.name} accessibilityLabel={props.accessibilityLabel ?? ""}
    class="shrink-0 overflow-hidden rounded-full bg-accent"
    fallbackClass="items-center justify-center font-semibold text-accent-foreground"
    style={{ width: props.size ?? 44, height: props.size ?? 44 }}>
    <If when={props.url}><View class="absolute inset-0"><DiscoveryCover url={props.url!} quiet /></View></If>
  </Avatar>;
}
