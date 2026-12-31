"use strict";
// Every chapter is readable without scripts. Play its demonstration once as it comes into view.
const motion = matchMedia('(prefers-reduced-motion: no-preference)');
const chapters = document.querySelectorAll('[data-enter]');
const progress = document.querySelector('.progress');
const preview = document.querySelector('.mac img');
let observer;
if (!preview.complete) {
    const picture = preview.parentElement;
    const ready = () => picture.classList.remove('loading');
    picture.classList.add('loading');
    preview.addEventListener('load', ready, { once: true });
    preview.addEventListener('error', ready, { once: true });
}
function updateProgress() {
    const height = document.documentElement.scrollHeight - innerHeight;
    const ratio = height > 0 ? Math.min(1, Math.max(0, scrollY / height)) : 0;
    progress.style.transform = 'scaleX(' + ratio + ')';
}
// Draw only while a short cue is playing. CSS and these overlays use the same start time.
function playScene(container, seconds, draw) {
    const canvas = document.createElement('canvas');
    canvas.className = 'scene-effects';
    canvas.setAttribute('aria-hidden', 'true');
    const ctx = canvas.getContext('2d');
    if (!ctx)
        return;
    const width = container.clientWidth;
    const height = container.clientHeight;
    const scale = Math.min(devicePixelRatio, 2, Math.sqrt(1800000 / (width * height)));
    canvas.width = Math.round(width * scale);
    canvas.height = Math.round(height * scale);
    ctx.scale(scale, scale);
    container.append(canvas);
    const start = performance.now();
    const frame = (now) => {
        const t = Math.max(0, now - start) / 1000;
        const box = container.getBoundingClientRect();
        if (t >= seconds ||
            !motion.matches ||
            box.bottom < 0 ||
            box.top > innerHeight ||
            container.clientWidth !== width) {
            canvas.remove();
            return;
        }
        ctx.clearRect(0, 0, width, height);
        draw(ctx, t, width, height);
        requestAnimationFrame(frame);
    };
    requestAnimationFrame(frame);
}
function curve(a, b, c, d) {
    return (t) => {
        const u = 1 - t;
        return [0, 1].map((i) => u ** 3 * a[i] + 3 * u * u * t * b[i] + 3 * t * t * u * c[i] + t ** 3 * d[i]);
    };
}
function glint(ctx, x, y, size) {
    ctx.beginPath();
    ctx.moveTo(x, y - size);
    ctx.quadraticCurveTo(x, y, x + size, y);
    ctx.quadraticCurveTo(x, y, x, y + size);
    ctx.quadraticCurveTo(x, y, x - size, y);
    ctx.quadraticCurveTo(x, y, x, y - size);
    ctx.fill();
}
// The head follows a cubic path. A short fan of sparks peels away from the wake.
function comet(ctx, path, p, color, radius) {
    if (p <= 0 || p > 1.55)
        return;
    const end = Math.min(p, 1);
    const [x, y] = path(end);
    const start = Math.max(0, p - 0.42);
    ctx.save();
    if (start < end) {
        const tail = path(start);
        const gradient = ctx.createLinearGradient(...tail, x, y);
        gradient.addColorStop(0, color + '00');
        gradient.addColorStop(0.7, color + '99');
        gradient.addColorStop(1, color);
        ctx.lineWidth = radius * 0.38;
        ctx.strokeStyle = gradient;
        ctx.beginPath();
        ctx.moveTo(...tail);
        for (let i = 1; i <= 36; i++)
            ctx.lineTo(...path(start + ((end - start) * i) / 36));
        ctx.stroke();
    }
    ctx.fillStyle = color;
    for (let i = 0; i < 38; i++) {
        const age = i / 72;
        if (p - age < 0 || p - age > 1)
            continue;
        const [sx, sy] = path(p - age);
        ctx.globalAlpha = 1 - age * 1.9;
        glint(ctx, sx + Math.cos(i * 9) * age * 38, sy + Math.sin(i * 17) * age * 61, radius * (i % 4 ? 0.28 : 0.74));
    }
    ctx.globalAlpha = Math.min(1, (1.55 - p) * 2);
    ctx.shadowBlur = 14;
    ctx.shadowColor = color;
    glint(ctx, x, y, radius * 1.65);
    ctx.restore();
}
// Project the folded wings around the plane's longitudinal axis as it banks.
function paperPlane(ctx, path, p, size) {
    const [x, y] = path(p);
    const [aheadX, aheadY] = path(p + 0.001);
    const roll = 0.35 + 0.93 * Math.sin(3.6 * Math.PI * p);
    function vertex(forward, across, depth) {
        const z = across * Math.sin(roll) + depth * Math.cos(roll);
        const k = size / (1 - z * 0.32);
        return [k * forward, k * (across * Math.cos(roll) - depth * Math.sin(roll))];
    }
    ctx.save();
    ctx.translate(x, y);
    ctx.rotate(Math.atan2(aheadY - y, aheadX - x));
    ctx.globalAlpha = Math.min(1, (1 - p) * 10);
    const tip = vertex(0.77, 0, 0);
    const spine = vertex(-0.37, 0, -0.26);
    const fold = vertex(-0.42, 0, 0.04);
    function face(b, c, ink) {
        ctx.beginPath();
        ctx.moveTo(...tip);
        ctx.lineTo(...b);
        ctx.lineTo(...c);
        ctx.closePath();
        ctx.fillStyle = ink;
        ctx.fill();
    }
    face(spine, fold, '#402496');
    for (const side of [-1, 1]) {
        const wing = vertex(-0.7, side * 0.52, 0.12);
        const edge = vertex(-0.35, side * 0.05, 0);
        face(spine, edge, '#4738aa');
        face(edge, wing, side * Math.sin(roll) > 0 ? '#7259ee' : '#aa9cff');
        face(edge, fold, '#5542ce');
    }
    ctx.restore();
}
function launchPlane() {
    const hero = document.querySelector('.tile-hero');
    if (hero.getBoundingClientRect().top < 0)
        return;
    const w = hero.clientWidth;
    const plane = hero.querySelector('.plane').getBoundingClientRect();
    const finish = plane.width
        ? [plane.left + plane.width / 2, plane.top + plane.height / 2 - hero.getBoundingClientRect().top]
        : [w + 35, 74];
    const altitude = w < 641 ? 18 : 24;
    const turn = [finish[0] - Math.min(0.078 * w, 86), finish[1] + 24];
    const ascent = curve([-48, 465], [0.15 * w, 425], [-0.05 * w, altitude], [0.29 * w, altitude]);
    const arc = curve([0.29 * w, altitude], [0.63 * w, altitude], [turn[0], altitude], turn);
    const bank = curve(turn, [turn[0], turn[1] + 39], [finish[0] - 24, finish[1] + 24], finish);
    const flight = (p) => p < 0.4 ? ascent(p / 0.4) : p < 0.8 ? arc((p - 0.4) / 0.4) : bank((p - 0.8) / 0.2);
    hero.classList.add('launch');
    playScene(hero, 2.1, (ctx, t) => {
        const p = Math.min(t / 1.74, 1);
        // The nearest pass is over the lake. The plane recedes as it crosses the masthead.
        const size = Math.min(86, w * 0.11) * (0.36 + 0.8 * Math.exp(-(((p - 0.2) / 0.13) ** 2)));
        comet(ctx, flight, t / 1.74, '#8470ef', 4);
        if (p < 1)
            paperPlane(ctx, flight, p, size);
    });
}
function point(container, element, x, y) {
    const el = element.getBoundingClientRect();
    const box = container.getBoundingClientRect();
    return [el.left - box.left + x * el.width, el.top - box.top + y * el.height];
}
// Link the selected title to the prompt, then bring the accepted reply back to the document.
function showEdit(frame) {
    let send, receive;
    playScene(frame, 4.76, (ctx, t, w, h) => {
        if (t < 1.86)
            return;
        if (!send) {
            const anchor = (selector, x, y) => point(frame, frame.querySelector(selector), x, y);
            const from = anchor('.draft-title', 1, 1);
            const to = anchor('.request', 0.1, 0);
            const reply = anchor('.acceptance', 0.23, 0.5);
            const title = anchor('.live-title', 0.5, 0.75);
            if (w > 1.4 * h) {
                send = curve(from, [w * 0.76, h * 0.36], [to[0] - 40, 0], to);
                receive = curve(reply, [w * 0.59, h * 0.51], [w * 0.64, h * 0.08], title);
            }
            else {
                send = curve(from, [w, h * 0.25], [w, h * 0.56], to);
                receive = curve(reply, [w * 0.42, h * 0.59], [-w * 0.21, h * 0.26], title);
            }
        }
        comet(ctx, send, (t - 1.86) / 0.51, '#8265ff', 7);
        comet(ctx, receive, (t - 3.93) / 0.5, '#7c5be9', 8);
    });
}
function lightLake(rewrite) {
    const night = rewrite.closest('.night');
    const lamp = point(night, night.querySelector('.night-sky'), 0.958, 0.632);
    const lines = [...rewrite.querySelectorAll('.revision span')];
    playScene(night, 4.9, (ctx, t, width, height) => {
        ctx.save();
        ctx.fillStyle = '#fff2d1';
        const fade = Math.min(t * 2, 1, 4.9 - t);
        for (let i = 0; i < 74; i++) {
            const x = ((i * 0.618) % 1) * width;
            const y = ((i * 0.31237) % 1) * height * 0.74;
            if (y > height * 0.1 && Math.abs(x - width / 2) < Math.min(width * 0.41, 380))
                continue;
            ctx.globalAlpha = fade * (0.5 + 0.5 * Math.sin(t * 3 + i));
            glint(ctx, x, y, 1.2 + (i % 6) * 0.73);
        }
        // Sweep a narrow beam out across the lake from the painted lighthouse.
        ctx.translate(...lamp);
        ctx.rotate(-0.14 + Math.sin(t * 1.15 - 1.25) * 0.48);
        const len = Math.min(width * 0.72, 980);
        const glow = ctx.createLinearGradient(0, 0, -len, 0);
        glow.addColorStop(0, '#ffcf77d9');
        glow.addColorStop(0.4, '#ffdb883f');
        glow.addColorStop(1, '#ffefb100');
        ctx.globalAlpha = fade / 7;
        ctx.fillStyle = glow;
        for (let i = 0; i < 10; i++) {
            const spread = len * (0.04 + 0.009 * i);
            ctx.beginPath();
            ctx.moveTo(0, 0);
            ctx.lineTo(-len, -spread);
            ctx.lineTo(-len, spread);
            ctx.fill();
        }
        ctx.restore();
        if (t < 1.28 || t > 3.75)
            return;
        lines.forEach((line, i) => {
            const a = point(night, line, 0, 0.88);
            const b = point(night, line, 1, 0.88);
            const trail = (p) => [a[0] + p * (b[0] - a[0]), a[1] - 3 * Math.sin(p * Math.PI)];
            comet(ctx, trail, i ? (t - 2.06) / 1.07 : (t - 1.28) / 0.78, '#ffcd73', 5.5);
        });
    });
}
function setupMotion() {
    observer?.disconnect();
    document.querySelector('.tile-hero').classList.remove('launch');
    document.querySelectorAll('.phones img[aria-hidden]').forEach((image) => image.remove());
    chapters.forEach((chapter) => chapter.classList.remove('waiting', 'entered'));
    if (!motion.matches || !('IntersectionObserver' in window))
        return;
    observer = new IntersectionObserver((entries) => {
        for (const entry of entries) {
            if (!entry.isIntersecting || entry.intersectionRatio < 0.12)
                continue;
            const chapter = entry.target;
            chapter.classList.replace('waiting', 'entered');
            observer.unobserve(chapter);
            if (chapter.matches('.editor-frame'))
                showEdit(chapter);
            if (chapter.matches('.rewrite'))
                lightLake(chapter);
            if (chapter.matches('.phones')) {
                // The three screens share one transparent source and separate into a fan on entry.
                const screen = chapter.querySelector('img');
                for (let i = 0; i < 2; i++) {
                    const copy = screen.cloneNode();
                    copy.setAttribute('aria-hidden', 'true');
                    chapter.append(copy);
                }
            }
        }
    }, { rootMargin: '0px 0px -52px 0px', threshold: 0.12 });
    for (const chapter of chapters) {
        chapter.classList.add('waiting');
        observer.observe(chapter);
    }
}
setupMotion();
if (motion.matches)
    launchPlane();
motion.addEventListener('change', setupMotion);
updateProgress();
addEventListener('scroll', updateProgress, { passive: true });
addEventListener('resize', updateProgress);
