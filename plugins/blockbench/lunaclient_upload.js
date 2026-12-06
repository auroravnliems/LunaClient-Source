/*
 * LunaClient — Đăng cosmetic lên LunaClient (plugin Blockbench, việc 6, 28/11/2026).
 *
 * Cài: Blockbench → File → Plugins → biểu tượng "Load Plugin from File" → chọn tệp này.
 * Dùng: File → Export → "Đăng lên LunaClient". Lần đầu sẽ mở trình duyệt đăng nhập Discord (tài khoản LunaClient).
 *
 * Plugin chỉ gửi nguyên dự án (.bbmodel, texture nhúng) + một ảnh chụp khung nhìn. Máy chủ tự chuyển sang gói LunaClient
 * và kiểm tra (services/badge-api/src/submissions.rs), rồi staff duyệt trong Discord. Mỗi tháng tối đa 2 món.
 * Yêu cầu mô hình: Box UV, chỉ khối lập phương, tối đa 512 khối, texture PNG tối đa 1024×1024; dựng như đang đặt trên
 * người chơi (cổ ở toạ độ 0, 24, 0 — giống mẫu "Modded Entity" / khung người chơi của Blockbench).
 */
(function () {
    const API = 'https://luna-badge.asgmc.net';
    const TOKEN_KEY = 'lunaclient.token';
    const KINDS = { head: 'Đầu (theo đầu)', back: 'Lưng (theo thân)', shoulder: 'Vai (theo thân)', hip: 'Hông (theo thân)' };
    const STATUS = { pending: 'Đang chờ duyệt', approved: 'Đã duyệt', rejected: 'Bị từ chối' };
    let actions = [];

    function esc(s) {
        return String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
    }

    function toast(text, ms) {
        Blockbench.showQuickMessage(text, ms || 2500);
    }

    function alertBox(title, message) {
        Blockbench.showMessageBox({ title, message: esc(message), icon: 'info' });
    }

    function openLink(url) {
        if (typeof Blockbench.openLink === 'function') Blockbench.openLink(url);
        else window.open(url, '_blank');
    }

    async function sha256Hex(text) {
        const buf = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text));
        return Array.from(new Uint8Array(buf), (b) => b.toString(16).padStart(2, '0')).join('');
    }

    function randomHex(n) {
        return Array.from(crypto.getRandomValues(new Uint8Array(n)), (b) => b.toString(16).padStart(2, '0')).join('');
    }

    async function api(path, opts) {
        const token = localStorage.getItem(TOKEN_KEY);
        const headers = Object.assign({ 'Content-Type': 'application/json' }, opts && opts.headers);
        if (token) headers.Authorization = 'Bearer ' + token;
        return fetch(API + path, Object.assign({}, opts, { headers }));
    }

    async function errorText(res) {
        try {
            const j = await res.clone().json();
            if (j && j.error) return j.error;
        } catch (e) { /* không phải JSON */ }
        const t = await res.text().catch(() => '');
        return t || 'HTTP ' + res.status;
    }

    /** Đăng nhập tài khoản LunaClient qua Discord (mã thiết bị, giống launcher). Trả về true nếu xong. */
    async function login() {
        const verifier = randomHex(32);
        const start = await fetch(API + '/v1/account/login/start', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ verifierHash: await sha256Hex(verifier) }),
        });
        if (start.status === 503) {
            alertBox('LunaClient', 'Máy chủ chưa bật đăng nhập Discord. Thử lại sau.');
            return false;
        }
        if (!start.ok) {
            alertBox('LunaClient', 'Không bắt đầu đăng nhập được: ' + (await errorText(start)));
            return false;
        }
        const { id, url } = await start.json();
        openLink(url);
        toast('Đang chờ bạn đăng nhập Discord trong trình duyệt…', 5000);
        const until = Date.now() + 10 * 60 * 1000;
        while (Date.now() < until) {
            await new Promise((r) => setTimeout(r, 2000));
            const res = await fetch(API + '/v1/account/login/poll', {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({ id, verifier }),
            });
            if (res.status === 202 || res.status === 429) continue;
            if (res.ok) {
                const j = await res.json();
                localStorage.setItem(TOKEN_KEY, j.token);
                toast('Đã đăng nhập: ' + j.account.name);
                return true;
            }
            alertBox('LunaClient', 'Đăng nhập không thành công: ' + (await errorText(res)));
            return false;
        }
        alertBox('LunaClient', 'Hết thời gian chờ đăng nhập.');
        return false;
    }

    async function ensureLogin() {
        if (localStorage.getItem(TOKEN_KEY)) {
            const me = await api('/v1/account/me');
            if (me.ok) return true;
            if (me.status === 401) localStorage.removeItem(TOKEN_KEY);
            else {
                alertBox('LunaClient', 'Không kết nối được máy chủ LunaClient: ' + (await errorText(me)));
                return false;
            }
        }
        return login();
    }

    /** Dự án hiện tại dạng .bbmodel (đối tượng), bảo đảm texture nhúng base64. */
    function projectModel() {
        const model = Codecs.project.compile({ raw: true, bitmaps: true });
        const data = typeof model === 'string' ? JSON.parse(model) : model;
        (data.textures || []).forEach((t, i) => {
            if (t.source && String(t.source).startsWith('data:image/png;base64,')) return;
            const tex = Texture.all[i];
            if (!tex) return;
            t.source = typeof tex.getDataURL === 'function' ? tex.getDataURL() : 'data:image/png;base64,' + tex.getBase64();
        });
        return data;
    }

    /** Ảnh chụp khung nhìn, thu về rộng tối đa 512 px (máy chủ nhận ≤ 1 MB). */
    function screenshot() {
        return new Promise((resolve) => {
            const preview = Preview.selected;
            if (!preview || typeof preview.screenshot !== 'function') return resolve(null);
            try {
                preview.screenshot({ crop: true }, (dataUrl) => {
                    if (!dataUrl) return resolve(null);
                    const img = new Image();
                    img.onload = () => {
                        const scale = Math.min(1, 512 / img.width, 512 / img.height);
                        const c = document.createElement('canvas');
                        c.width = Math.max(1, Math.round(img.width * scale));
                        c.height = Math.max(1, Math.round(img.height * scale));
                        c.getContext('2d').drawImage(img, 0, 0, c.width, c.height);
                        resolve(c.toDataURL('image/png'));
                    };
                    img.onerror = () => resolve(null);
                    img.src = dataUrl;
                });
            } catch (e) {
                resolve(null);
            }
        });
    }

    function localCheck() {
        if (!Project) return 'Chưa mở dự án nào.';
        const cubes = Cube.all.filter((c) => c.export !== false);
        if (cubes.length === 0) return 'Mô hình chưa có khối nào.';
        if (cubes.length > 512) return 'Tối đa 512 khối (đang ' + cubes.length + ').';
        if (Project.box_uv === false || cubes.some((c) => c.box_uv === false)) {
            return 'Mô hình phải dùng Box UV (File → Project → bật Box UV).';
        }
        if (typeof Mesh !== 'undefined' && Mesh.all.length > 0) return 'Chỉ hỗ trợ khối lập phương (dự án có mesh).';
        if (Texture.all.length === 0) return 'Mô hình cần một texture.';
        return null;
    }

    async function submit(form) {
        if (!(await ensureLogin())) return;
        toast('Đang chụp ảnh và gửi…', 4000);
        const body = {
            name: form.name,
            kind: form.kind,
            share: !!form.share,
            bbmodel: projectModel(),
            preview: await screenshot(),
        };
        const res = await api('/v1/account/cosmetics/submit', { method: 'POST', body: JSON.stringify(body) });
        if (res.status === 401) {
            localStorage.removeItem(TOKEN_KEY);
            alertBox('LunaClient', 'Phiên đăng nhập đã hết. Bấm đăng lại để đăng nhập.');
            return;
        }
        if (res.status === 413) {
            alertBox('LunaClient', 'Dự án quá lớn (tối đa khoảng 8 MB). Giảm cỡ texture rồi thử lại.');
            return;
        }
        if (!res.ok) {
            alertBox('Chưa gửi được', await errorText(res));
            return;
        }
        const j = await res.json();
        alertBox(
            'Đã gửi',
            '"' + j.submission.name + '" đang chờ staff duyệt (tháng này ' + j.used + '/' + j.limit + '). ' +
                'Duyệt xong món sẽ hiện trong tab Tủ đồ của launcher; bot Discord cũng sẽ nhắn riêng cho bạn.'
        );
    }

    function openSubmitDialog() {
        const problem = localCheck();
        if (problem) {
            alertBox('Chưa đăng được', problem);
            return;
        }
        new Dialog({
            id: 'lunaclient_upload_dialog',
            title: 'Đăng lên LunaClient',
            width: 520,
            form: {
                name: { label: 'Tên món', type: 'text', value: (Project.name || '').slice(0, 48) },
                kind: { label: 'Đeo ở', type: 'select', options: KINDS, value: 'head' },
                share: { label: 'Cho mọi người dùng sau khi duyệt', type: 'checkbox', value: true },
                info: {
                    type: 'info',
                    text:
                        'Mỗi tháng tối đa 2 món (món bị từ chối được trả lại suất). Staff xem ảnh chụp khung nhìn hiện tại, ' +
                        'nên xoay mô hình cho dễ nhìn trước khi gửi. Không gửi nội dung của người khác.',
                },
            },
            onConfirm(form) {
                const name = String(form.name || '').trim();
                if (!name || name.length > 48) {
                    alertBox('LunaClient', 'Tên món cần 1–48 ký tự.');
                    return false;
                }
                submit(Object.assign({}, form, { name })).catch((e) => alertBox('Lỗi', String(e && e.message || e)));
            },
        }).show();
    }

    async function openMineDialog() {
        if (!(await ensureLogin())) return;
        const res = await api('/v1/account/cosmetics/submissions');
        if (!res.ok) {
            alertBox('LunaClient', 'Không tải được danh sách: ' + (await errorText(res)));
            return;
        }
        const j = await res.json();
        const rows = j.items.length
            ? j.items
                  .map(
                      (s) =>
                          '<li><b>' + esc(s.name) + '</b> · ' + esc(KINDS[s.kind] || s.kind) + ' · ' + esc(STATUS[s.status] || s.status) +
                          (s.reason ? '<br><i>Lý do: ' + esc(s.reason) + '</i>' : '') + '</li>'
                  )
                  .join('')
            : '<li>Chưa gửi món nào.</li>';
        new Dialog({
            id: 'lunaclient_mine_dialog',
            title: 'Món đã đăng lên LunaClient',
            width: 560,
            lines: ['<p>Tháng này: ' + j.used + '/' + j.limit + '</p><ul style="padding-left:18px;line-height:1.6">' + rows + '</ul>'],
            buttons: ['Đóng', 'Đăng xuất'],
            cancelIndex: 0,
            onButton(i) {
                if (i === 1) {
                    api('/v1/account/logout', { method: 'POST' }).catch(() => {});
                    localStorage.removeItem(TOKEN_KEY);
                    toast('Đã đăng xuất LunaClient');
                }
            },
        }).show();
    }

    Plugin.register('lunaclient_upload', {
        title: 'Đăng lên LunaClient',
        author: 'LunaClient',
        description: 'Gửi mô hình Box UV làm cosmetic (đầu / lưng / vai / hông) cho LunaClient, staff duyệt qua Discord.',
        icon: 'cloud_upload',
        version: '1.0.0',
        variant: 'both',
        onload() {
            actions = [
                new Action('lunaclient_upload', { name: 'Đăng lên LunaClient', icon: 'cloud_upload', click: openSubmitDialog }),
                new Action('lunaclient_mine', {
                    name: 'Món đã đăng lên LunaClient',
                    icon: 'checklist',
                    click: () => openMineDialog().catch((e) => alertBox('Lỗi', String(e && e.message || e))),
                }),
            ];
            actions.forEach((a) => MenuBar.addAction(a, 'file.export'));
        },
        onunload() {
            actions.forEach((a) => a.delete());
        },
    });
})();
