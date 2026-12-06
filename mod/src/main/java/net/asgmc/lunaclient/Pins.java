package net.asgmc.lunaclient;

import java.util.List;
import java.util.Locale;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.ServerList;

/** Server được ghim cố định đầu danh sách Multiplayer (không kéo xuống, sửa hay xoá được). */
public final class Pins {
    private Pins() {}

    public static List<LunaConfig.Server> servers() {
        return LunaConfig.get().servers;
    }

    public static int count() {
        return servers().size();
    }

    private static String norm(String address) {
        return address == null ? "" : address.trim().toLowerCase(Locale.ROOT);
    }

    public static boolean isPinned(ServerData data) {
        if (data == null) {
            return false;
        }
        String ip = norm(data.ip);
        for (LunaConfig.Server s : servers()) {
            if (norm(s.address).equals(ip)) {
                return true;
            }
        }
        return false;
    }

    /**
     * Mục đã lưu trong servers.dat cho địa chỉ này (kèm lựa chọn resource pack game đã nhớ), không có thì tạo mới.
     * Vào server bằng nút riêng của client phải dùng mục này: ServerData mới tinh có trạng thái pack "Hỏi",
     * nên server có pack bắt buộc (Nexo…) sẽ hỏi lại mỗi lần vào dù người chơi đã đồng ý.
     */
    public static ServerData saved(String name, String address) {
        String ip = norm(address);
        ServerList list = new ServerList(Minecraft.getInstance());
        list.load();
        for (int i = 0; i < list.size(); i++) {
            if (norm(list.get(i).ip).equals(ip)) {
                return list.get(i);
            }
        }
        ServerData hidden = list.get(address.trim());
        return hidden != null ? hidden : new ServerData(name, address.trim(), ServerData.Type.OTHER);
    }

    /**
     * Đưa server ghim lên đầu đúng thứ tự (giữ lại icon/tuỳ chọn game đã lưu nếu có).
     * Gọi sau khi game đọc servers.dat, nên sửa file bằng tay cũng không đẩy được server xuống.
     */
    public static void enforce(List<ServerData> list) {
        List<LunaConfig.Server> pins = servers();
        for (int i = pins.size() - 1; i >= 0; i--) {
            LunaConfig.Server pin = pins.get(i);
            ServerData found = null;
            for (int j = 0; j < list.size(); j++) {
                if (norm(list.get(j).ip).equals(norm(pin.address))) {
                    found = list.remove(j);
                    break;
                }
            }
            if (found == null) {
                found = new ServerData(pin.name, pin.address.trim(), ServerData.Type.OTHER);
            }
            found.name = pin.name;
            list.add(0, found);
        }
    }
}
