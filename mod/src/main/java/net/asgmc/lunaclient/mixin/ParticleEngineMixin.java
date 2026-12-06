package net.asgmc.lunaclient.mixin;

import net.asgmc.lunaclient.features.Lod;
import net.minecraft.client.particle.Particle;
import net.minecraft.client.particle.ParticleEngine;
import net.minecraft.core.particles.ParticleOptions;
import net.minecraft.core.particles.ParticleTypes;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * Giảm hạt hiệu ứng ({@link Lod}). Cả 10 bản game (1.21.1 → 26.3) có cùng chữ ký {@code createParticle(ParticleOptions,
 * 6×double)}, {@code add(Particle)}, {@code tick()}, {@code countParticles()} (soi bằng javap 28/11/2026).
 * Hạt server gửi (kể cả "ép hiện") đi qua {@code ClientLevel.addParticle → LevelRenderer → createParticle}; hạt vỡ khối,
 * pháo hoa… gọi thẳng {@code add} — nên chặn cả hai.
 *
 * <p><b>Ngoại lệ pháo hoa</b> (crash "Ticking Particle" 01/12/2026): soi javap 1.21.1/1.21.11/26.3 thì
 * {@code createParticle} chỉ có 3 chỗ gọi — {@code doAddParticle} (có kiểm null) và 2 chỗ trong
 * {@code FireworkParticles$Starter}; riêng {@code Starter.createParticle} ép kiểu kết quả sang {@code SparkParticle}
 * rồi gọi thẳng {@code setTrail} KHÔNG kiểm null → trả null cho {@code FIREWORK} là văng game (NPE). Vì vậy hạt
 * {@code FIREWORK} không bao giờ bị bỏ ở {@code createParticle}; nó vẫn bị trần số hạt chặn ở {@code add} (huỷ
 * {@code add} vẫn trả hạt không-null cho bên gọi nên an toàn).
 */
@Mixin(ParticleEngine.class)
public abstract class ParticleEngineMixin {
    @Shadow
    public abstract String countParticles();

    @Inject(method = "createParticle", at = @At("HEAD"), cancellable = true)
    private void lunaclient$lodCreate(ParticleOptions options, double x, double y, double z, double vx, double vy, double vz,
            CallbackInfoReturnable<Particle> cir) {
        // Pháo hoa: bên gọi không kiểm null (xem chú thích lớp) — không được trả null.
        if (options.getType() == ParticleTypes.FIREWORK) {
            return;
        }
        if (Lod.dropOnCreate(x, y, z)) {
            cir.setReturnValue(null);
        }
    }

    @Inject(method = "add", at = @At("HEAD"), cancellable = true)
    private void lunaclient$lodAdd(Particle particle, CallbackInfo ci) {
        if (Lod.dropOnAdd()) {
            ci.cancel();
        }
    }

    @Inject(method = "tick", at = @At("TAIL"))
    private void lunaclient$lodCount(CallbackInfo ci) {
        Lod.afterParticleTick(countParticles());
    }
}
