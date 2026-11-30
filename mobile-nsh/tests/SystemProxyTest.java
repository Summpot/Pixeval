import io.github.pixeval.mobile.PixevalProxy;
import java.io.IOException;
import java.net.*;
import java.util.Collections;
import java.util.List;

/** Run on a JDK alongside PixevalProxy.java. The selection is private to this process. */
public final class SystemProxyTest {
    public static void main(String[] args) {
        ProxySelector previous = ProxySelector.getDefault();
        try {
            ProxySelector.setDefault(new ProxySelector() {
                public List<Proxy> select(URI origin) {
                    if ("excluded.invalid".equals(origin.getHost()))
                        return Collections.singletonList(Proxy.NO_PROXY);
                    Proxy.Type type = "socks.invalid".equals(origin.getHost()) ? Proxy.Type.SOCKS : Proxy.Type.HTTP;
                    return Collections.singletonList(new Proxy(type, InetSocketAddress.createUnresolved("test.invalid", 8118)));
                }
                public void connectFailed(URI uri, SocketAddress address, IOException error) { }
            });
            expect("http://test.invalid:8118", PixevalProxy.select("https://art.invalid/image"));
            expect("", PixevalProxy.select("https://excluded.invalid/"));
            expect(null, PixevalProxy.select("https://socks.invalid/"));
            expect(null, PixevalProxy.select("bad URI"));
            ProxySelector.setDefault(null);
            expect("", PixevalProxy.select("https://art.invalid/image"));
        } finally {
            ProxySelector.setDefault(previous);
        }
    }
    private static void expect(String expected, String actual) {
        if (!java.util.Objects.equals(expected, actual)) throw new AssertionError(actual);
    }
}
