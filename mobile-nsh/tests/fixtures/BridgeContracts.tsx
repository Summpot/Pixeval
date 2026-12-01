import { mount, signal, Text } from "nsh";
import { MobileAccounts } from "pixeval/reader";
import { BridgeFixture } from "pixeval/bridge-test";

mount(() => {
  const result = signal("");
  async function read() {
    const responses = await BridgeFixture.responses();
    const saved = await MobileAccounts.list();
    result.set(JSON.stringify({ ...responses, saved }));
  }
  void read().catch(error => result.set(String(error)));
  return <If when={result()}><Text testID="bridge-result">{result()}</Text></If>;
});
