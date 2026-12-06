package net.asgmc.lunadetector;

import java.time.Instant;
import java.util.UUID;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicReference;

/** Trạng thái phát hiện của một người chơi online. Các trường volatile được ghi từ nhiều luồng. */
final class PlayerState {
    final UUID uuid;
    final String name;
    final long joinedAtMillis = System.currentTimeMillis();

    volatile HelloParser.Hello hello;
    volatile boolean channel;
    volatile boolean badge;

    /** Lần đầu được coi là dùng client trong phiên. */
    final AtomicReference<Instant> since = new AtomicReference<>();
    final AtomicBoolean eventFired = new AtomicBoolean();
    final AtomicBoolean fireScheduled = new AtomicBoolean();

    PlayerState(UUID uuid, String name) {
        this.uuid = uuid;
        this.name = name;
    }
}
