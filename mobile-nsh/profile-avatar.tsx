import { Text, View } from "nsh";
import { Avatar } from "nsh/base";
import { DiscoveryCover } from "pixeval/reader";

/** The initials remain visible if the account's image request fails. */
export function ProfileAvatar(props: { name: string; url?: string | null; size?: number }) {
  return <Avatar name={props.name} class="shrink-0 overflow-hidden rounded-full bg-accent"
    style={{ width: props.size ?? 44, height: props.size ?? 44 }}
    fallback={<Text class="font-semibold text-accent-foreground">{Array.from(props.name.trim())[0] ?? ""}</Text>}>
    <If when={props.url}><View class="absolute inset-0"><DiscoveryCover url={props.url!} quiet /></View></If>
  </Avatar>;
}
