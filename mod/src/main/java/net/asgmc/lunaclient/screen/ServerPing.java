package net.asgmc.lunaclient.screen;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.Hashtable;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import javax.naming.directory.Attribute;
import javax.naming.directory.InitialDirContext;
import net.asgmc.lunaclient.LunaClientMod;

/**
 * Hỏi trạng thái server (Server List Ping, giao thức chung mọi bản) cho thẻ server ở màn hình chính: số người + độ trễ.
 * Tự viết thay vì dùng ServerStatusPinger của game vì chữ ký hàm đó đổi qua từng bản. Chạy trên luồng riêng, đệm 30 giây.
 */
public final class ServerPing {
    private ServerPing() {}

    /** {@code online < 0} = không vào được. */
    public record Status(int online, int max, long latencyMs) {}

    private record Cached(Status status, long at) {}

    private static final Map<String, Cached> CACHE = new ConcurrentHashMap<>();
    private static final Map<String, Boolean> RUNNING = new ConcurrentHashMap<>();
    private static final long TTL = 30_000;

    /** Kết quả gần nhất (null = đang hỏi lần đầu); quá 30 giây thì hỏi lại ở nền. */
    public static Status get(String address) {
        Cached c = CACHE.get(address);
        if ((c == null || System.currentTimeMillis() - c.at() > TTL) && RUNNING.putIfAbsent(address, true) == null) {
            Thread t = new Thread(() -> {
                Status s;
                try {
                    s = ping(address);
                } catch (Exception e) {
                    LunaClientMod.LOGGER.debug("Ping {}: {}", address, e.toString());
                    s = new Status(-1, 0, 0);
                }
                CACHE.put(address, new Cached(s, System.currentTimeMillis()));
                RUNNING.remove(address);
            }, "LunaClient-Ping");
            t.setDaemon(true);
            t.start();
        }
        return c == null ? null : c.status();
    }

    /** Tra bản ghi SRV _minecraft._tcp như game (server dùng cổng riêng sau tên miền). */
    private static InetSocketAddress resolve(String address) {
        String host = address.trim();
        int port = 25565;
        int colon = host.lastIndexOf(':');
        if (colon > 0 && host.indexOf(':') == colon) {
            port = Integer.parseInt(host.substring(colon + 1));
            return new InetSocketAddress(host.substring(0, colon), port);
        }
        try {
            Hashtable<String, String> env = new Hashtable<>();
            env.put("java.naming.factory.initial", "com.sun.jndi.dns.DnsContextFactory");
            env.put("com.sun.jndi.dns.timeout.initial", "2000");
            Attribute srv = new InitialDirContext(env).getAttributes("_minecraft._tcp." + host, new String[] {"SRV"}).get("SRV");
            if (srv != null && srv.size() > 0) {
                String[] p = srv.get(0).toString().split(" ");
                String target = p[3].endsWith(".") ? p[3].substring(0, p[3].length() - 1) : p[3];
                return new InetSocketAddress(target, Integer.parseInt(p[2]));
            }
        } catch (Exception ignored) {
            // Không có SRV: dùng cổng mặc định.
        }
        return new InetSocketAddress(host, port);
    }

    private static void varInt(DataOutputStream out, int v) throws IOException {
        while ((v & ~0x7F) != 0) {
            out.writeByte((v & 0x7F) | 0x80);
            v >>>= 7;
        }
        out.writeByte(v);
    }

    private static int readVarInt(DataInputStream in) throws IOException {
        int v = 0, shift = 0, b;
        do {
            b = in.readUnsignedByte();
            v |= (b & 0x7F) << shift;
            shift += 7;
            if (shift > 35) {
                throw new IOException("VarInt quá dài");
            }
        } while ((b & 0x80) != 0);
        return v;
    }

    private static void packet(DataOutputStream out, byte[] body) throws IOException {
        varInt(out, body.length);
        out.write(body);
    }

    private static Status ping(String address) throws Exception {
        InetSocketAddress addr = resolve(address);
        try (Socket s = new Socket()) {
            s.connect(addr, 3000);
            s.setSoTimeout(3000);
            DataOutputStream out = new DataOutputStream(s.getOutputStream());
            DataInputStream in = new DataInputStream(s.getInputStream());

            ByteArrayOutputStream hs = new ByteArrayOutputStream();
            DataOutputStream h = new DataOutputStream(hs);
            h.writeByte(0x00);
            varInt(h, -1); // phiên bản giao thức: -1 = chỉ hỏi trạng thái
            byte[] host = addr.getHostString().getBytes(StandardCharsets.UTF_8);
            varInt(h, host.length);
            h.write(host);
            h.writeShort(addr.getPort());
            varInt(h, 1);
            packet(out, hs.toByteArray());
            packet(out, new byte[] {0x00});

            readVarInt(in);
            if (readVarInt(in) != 0x00) {
                throw new IOException("gói lạ");
            }
            int len = readVarInt(in);
            if (len <= 0 || len > 1 << 20) {
                throw new IOException("trạng thái quá dài");
            }
            byte[] json = new byte[len];
            in.readFully(json);
            JsonObject players = JsonParser.parseString(new String(json, StandardCharsets.UTF_8)).getAsJsonObject()
                    .getAsJsonObject("players");

            long t0 = System.nanoTime();
            ByteArrayOutputStream pp = new ByteArrayOutputStream();
            DataOutputStream p = new DataOutputStream(pp);
            p.writeByte(0x01);
            p.writeLong(t0);
            packet(out, pp.toByteArray());
            readVarInt(in);
            readVarInt(in);
            in.readLong();
            long ms = (System.nanoTime() - t0) / 1_000_000;
            int online = players != null && players.has("online") ? players.get("online").getAsInt() : 0;
            int max = players != null && players.has("max") ? players.get("max").getAsInt() : 0;
            return new Status(online, max, ms);
        }
    }
}
