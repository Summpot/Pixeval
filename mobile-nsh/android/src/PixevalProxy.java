package io.github.pixeval.mobile;

import java.net.InetSocketAddress;
import java.net.Proxy;
import java.net.ProxySelector;
import java.net.URI;

/** Uses Android's per-destination selector, including proxy exclusions. */
public final class PixevalProxy {
    public static String select(String origin) {
        try {
            ProxySelector selector = ProxySelector.getDefault();
            if (selector == null) return "";
            for (Proxy proxy : selector.select(new URI(origin))) {
                if (proxy.type() == Proxy.Type.DIRECT) return "";
                if (proxy.type() == Proxy.Type.HTTP && proxy.address() instanceof InetSocketAddress) {
                    InetSocketAddress addr = (InetSocketAddress) proxy.address();
                    return new URI("http", null, addr.getHostString(), addr.getPort(), null, null, null).toASCIIString();
                }
                // The transport supports direct and HTTP proxies. Never silently bypass a required one.
                return null;
            }
            return null;
        } catch (Exception unavailable) { return null; }
    }
}
