package net.asgmc.lunadetector;

import java.time.Instant;

/**
 * Thông tin client của một người chơi đang online.
 *
 * @param brand   tên client (LunaClient / TachyonClient...), không bao giờ null
 * @param version phiên bản client, chuỗi rỗng nếu nguồn phát hiện không cung cấp
 * @param mc      phiên bản Minecraft mà client báo, chuỗi rỗng nếu không biết
 * @param source  nguồn phát hiện đang có hiệu lực
 * @param since   thời điểm lần đầu phát hiện trong phiên chơi hiện tại
 */
public record ClientInfo(String brand, String version, String mc, DetectionSource source, Instant since) {
}
