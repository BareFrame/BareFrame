/* ==========================================================================
   BareFrame — Interactive Particle Ring & Ambient Field (Vanilla Canvas 2D)
   - Sparse hero ring (~320 dots) with organic uneven thickness & slow rotation
   - Cursor attraction with per-dot strength/damping variation -> curved trailing stream
   - Smooth critically-damped spring return (~1–1.5s) with zero jitter
   - Subtle ambient dots (~40) with slow drift and gentle cursor repulsion
   - Text-region contrast attenuation, touch ripple, DPR cap (2), visibility & scroll culling
   - Static fallback when prefers-reduced-motion: reduce is active
   ========================================================================== */

(() => {
  'use strict';

  /* ------------------------------------------------------------------------
     Tunable Density & Physics Constants
     ------------------------------------------------------------------------ */
  const RING_DOTS = 320;      // Hero ring particle count (recommended: 250–400)
  const AMBIENT_DOTS = 40;    // Scattered ambient particle count (recommended: 30–50)

  const CURSOR_RADIUS = 200;  // px — attraction radius for ring particles
  const AMBIENT_PUSH_R = 130; // px — gentle repulsion radius for ambient dots
  const NEON_RATIO = 0.10;    // ~10% of ring dots in neon #CCFF00
  const ROTATION_SPEED = 0.042; // rad/s — slow, calm ring rotation

  /* Palette (60% #969696 · 30% #4A4A4A · 10% #CBFF00) */
  const COLOR_LIGHT_RING = '74, 74, 74';    // #4A4A4A on #969696 canvas
  const COLOR_DARK_RING = '213, 216, 220';  // #D5D8DC on dark grey canvas
  const COLOR_NEON = '203, 255, 0';         // #CBFF00

  const canvas = document.getElementById('particle-canvas');
  if (!canvas) return;
  const ctx = canvas.getContext('2d', { alpha: true });
  if (!ctx) return;

  const heroEl = document.querySelector('.hero-section');
  const heroTitleEl = document.querySelector('.hero-title');
  const heroSubEl = document.querySelector('.hero-subhead');
  const reduceMotionQuery = window.matchMedia('(prefers-reduced-motion: reduce)');
  const coarsePointerQuery = window.matchMedia('(pointer: coarse)');

  let reducedMotion = reduceMotionQuery.matches;
  let isTouch = coarsePointerQuery.matches || ('ontouchstart' in window && navigator.maxTouchPoints > 0 && coarsePointerQuery.matches);

  let width = 0;
  let height = 0;
  let dpr = 1;

  /* Hero anchor state (viewport coordinates, updated on resize & scroll) */
  const hero = {
    cx: 0,
    cy: 0,
    radius: 220,
    thickness: 44,
    visible: Boolean(heroEl),
    textRects: [],
  };

  /* Pointer & trail state */
  const pointer = {
    x: -9999,
    y: -9999,
    vx: 0,
    vy: 0,
    active: false,
    lastMoveTime: 0,
    trail: [], // recent cursor positions for curved trailing stream
  };

  /* Touch / scroll ripple state */
  const ripple = {
    strength: 0,
    phase: 0,
    originX: 0,
    originY: 0,
  };

  let ringParticles = [];
  let ambientParticles = [];
  let ringAngle = 0;
  let rafId = 0;
  let lastFrameTime = 0;
  let isDarkCanvas = false;

  /* ------------------------------------------------------------------------
     Helpers
     ------------------------------------------------------------------------ */
  function detectCanvasTheme() {
    const bg = getComputedStyle(document.documentElement).getPropertyValue('--bg').trim().toLowerCase();
    // Simple luminance check on hex --bg
    if (/^#[0-9a-f]{6}$/.test(bg)) {
      const r = parseInt(bg.slice(1, 3), 16);
      const g = parseInt(bg.slice(3, 5), 16);
      const b = parseInt(bg.slice(5, 7), 16);
      const lum = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
      isDarkCanvas = lum < 0.45;
    } else {
      isDarkCanvas = false;
    }
  }

  function gaussianRand() {
    // 3-sample sum in [-1, 1] for soft uneven ring thickness
    return ((Math.random() + Math.random() + Math.random()) / 3 - 0.5) * 2;
  }

  function measureHero() {
    if (!heroEl) {
      hero.visible = false;
      return;
    }
    const rect = heroEl.getBoundingClientRect();
    hero.visible = rect.bottom > -60 && rect.top < height + 60;

    const isMobile = width < 768;
    // Center behind the hero heading and app mockup
    hero.cx = rect.left + rect.width * (isMobile ? 0.5 : 0.46);
    hero.cy = rect.top + rect.height * (isMobile ? 0.28 : 0.48);

    // Diameter ~60–70% of hero height on desktop, smaller on mobile
    const desktopDiam = Math.min(rect.height * 0.64, width * 0.54);
    const mobileDiam = Math.min(width * 0.72, 290);
    hero.radius = Math.max(110, (isMobile ? mobileDiam : desktopDiam) * 0.5);
    hero.thickness = hero.radius * 0.24;

    hero.textRects = [];
    for (const el of [heroTitleEl, heroSubEl]) {
      if (!el) continue;
      const r = el.getBoundingClientRect();
      hero.textRects.push({
        left: r.left - 8,
        right: r.right + 8,
        top: r.top - 6,
        bottom: r.bottom + 6,
      });
    }
  }

  function buildRingParticles() {
    ringParticles = [];
    for (let i = 0; i < RING_DOTS; i++) {
      // Slightly jittered angle so dots look natural, never mechanically gridded
      const baseAngle = (i / RING_DOTS) * Math.PI * 2 + (Math.random() - 0.5) * 0.09;
      // Uneven thickness: combine gentle 3-lobe harmonic with soft Gaussian radial spread
      const harmonic = Math.sin(baseAngle * 3 + 0.8) * 0.22 + Math.cos(baseAngle * 2 - 0.5) * 0.14;
      const radialFactor = 1 + (gaussianRand() * 0.20 + harmonic * 0.16);
      const isNeon = Math.random() < NEON_RATIO;

      const x = hero.cx + Math.cos(baseAngle) * hero.radius * radialFactor;
      const y = hero.cy + Math.sin(baseAngle) * hero.radius * radialFactor;

      ringParticles.push({
        baseAngle,
        radialFactor,
        x,
        y,
        vx: 0,
        vy: 0,
        size: isNeon ? 2.0 + Math.random() * 1.1 : 1.45 + Math.random() * 1.25,
        baseAlpha: isNeon ? 0.68 + Math.random() * 0.24 : 0.40 + Math.random() * 0.50,
        isNeon,
        // Per-dot variation creates the smeared trailing stream instead of a clump
        pullStrength: 0.55 + Math.random() * 0.85,
        trailIndex: Math.floor(Math.random() * 10), // each dot follows a slightly different point in cursor trail
        springK: 14 + Math.random() * 7,           // returns smoothly over ~1–1.5s
        damping: 0.86 + Math.random() * 0.06,      // momentum + curved lag
        streamEnergy: 0,                           // 0..1 brightness boost while moving
      });
    }
  }

  function buildAmbientParticles() {
    ambientParticles = [];
    for (let i = 0; i < AMBIENT_DOTS; i++) {
      const angle = Math.random() * Math.PI * 2;
      const speed = 4 + Math.random() * 9; // px/sec — very slow drift
      const isNeon = Math.random() < 0.08;
      ambientParticles.push({
        x: Math.random() * width,
        y: Math.random() * height,
        vx: Math.cos(angle) * speed,
        vy: Math.sin(angle) * speed,
        baseVx: Math.cos(angle) * speed,
        baseVy: Math.sin(angle) * speed,
        size: 1.15 + Math.random() * 1.15,
        alpha: isNeon ? 0.30 + Math.random() * 0.18 : 0.16 + Math.random() * 0.20,
        isNeon,
      });
    }
  }

  function resize() {
    dpr = Math.min(window.devicePixelRatio || 1, 2);
    width = window.innerWidth;
    height = window.innerHeight;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    detectCanvasTheme();
    measureHero();

    if (ringParticles.length === 0) {
      buildRingParticles();
    } else {
      // Reposition static/resting dots smoothly around updated hero center
      for (let i = 0; i < ringParticles.length; i++) {
        const p = ringParticles[i];
        const a = p.baseAngle + ringAngle;
        p.x = hero.cx + Math.cos(a) * hero.radius * p.radialFactor;
        p.y = hero.cy + Math.sin(a) * hero.radius * p.radialFactor;
        p.vx = 0;
        p.vy = 0;
      }
    }

    if (ambientParticles.length === 0) {
      buildAmbientParticles();
    } else {
      for (let i = 0; i < ambientParticles.length; i++) {
        const a = ambientParticles[i];
        if (a.x > width) a.x = Math.random() * width;
        if (a.y > height) a.y = Math.random() * height;
      }
    }

    if (reducedMotion) {
      drawFrame();
    }
  }

  /* Soft attenuation only behind hero heading/subhead text so contrast stays crisp */
  function textFadeFactor(x, y) {
    const rects = hero.textRects;
    if (!rects || rects.length === 0) return 1;
    let minFactor = 1;
    const pad = 28;
    for (let i = 0; i < rects.length; i++) {
      const r = rects[i];
      if (x < r.left - pad || x > r.right + pad || y < r.top - pad || y > r.bottom + pad) {
        continue;
      }
      const dx = Math.max(r.left - x, 0, x - r.right);
      const dy = Math.max(r.top - y, 0, y - r.bottom);
      const dist = Math.hypot(dx, dy);
      const f = dist <= 0 ? 0.36 : 0.36 + 0.64 * Math.min(1, dist / pad);
      if (f < minFactor) minFactor = f;
    }
    return minFactor;
  }

  /* ------------------------------------------------------------------------
     Physics Step
     ------------------------------------------------------------------------ */
  function step(dt, now) {
    // 1. Update ambient dots (always lightweight even when hero is off-screen)
    const cursorActive = !isTouch && pointer.active;
    for (let i = 0; i < ambientParticles.length; i++) {
      const a = ambientParticles[i];

      if (cursorActive) {
        const dx = a.x - pointer.x;
        const dy = a.y - pointer.y;
        const distSq = dx * dx + dy * dy;
        if (distSq < AMBIENT_PUSH_R * AMBIENT_PUSH_R && distSq > 0.01) {
          const dist = Math.sqrt(distSq);
          const falloff = 1 - dist / AMBIENT_PUSH_R;
          const push = falloff * 950 * dt;
          a.vx += (dx / dist) * push;
          a.vy += (dy / dist) * push;
        }
      }

      // Gently relax back to slow ambient drift velocity
      a.vx += (a.baseVx - a.vx) * Math.min(1, 2.4 * dt);
      a.vy += (a.baseVy - a.vy) * Math.min(1, 2.4 * dt);

      a.x += a.vx * dt;
      a.y += a.vy * dt;

      if (a.x < -10) a.x = width + 10;
      else if (a.x > width + 10) a.x = -10;
      if (a.y < -10) a.y = height + 10;
      else if (a.y > height + 10) a.y = -10;
    }

    // 2. Skip hero ring physics when hero is scrolled out of view
    if (!hero.visible) return;

    ringAngle += ROTATION_SPEED * dt;

    // Decay touch/scroll ripple
    if (ripple.strength > 0.002) {
      ripple.phase += dt * 4.2;
      ripple.strength *= Math.pow(0.18, dt);
    } else {
      ripple.strength = 0;
    }

    const pointerSpeed = Math.hypot(pointer.vx, pointer.vy);
    const frameScale = dt * 60;

    for (let i = 0; i < ringParticles.length; i++) {
      const p = ringParticles[i];
      const a = p.baseAngle + ringAngle;

      // Subtle radial ripple on touch/scroll
      let rippleOffset = 0;
      if (ripple.strength > 0.002) {
        rippleOffset = Math.sin(a * 4 - ripple.phase) * ripple.strength * 22;
      }

      const homeX = hero.cx + Math.cos(a) * (hero.radius * p.radialFactor + rippleOffset);
      const homeY = hero.cy + Math.sin(a) * (hero.radius * p.radialFactor + rippleOffset);

      let repelled = false;

      if (cursorActive) {
        const dx = p.x - pointer.x;
        const dy = p.y - pointer.y;
        const dist = Math.hypot(dx, dy);

        if (dist < CURSOR_RADIUS) {
          repelled = true;
          const safeDist = Math.max(dist, 2);
          const nx = dx / safeDist;
          const ny = dy / safeDist;
          const falloff = 1 - dist / CURSOR_RADIUS;

          // Strong, smooth radial repulsion so dots unmistakably part away from cursor
          const repelAccel = (4400 + Math.min(pointerSpeed * 1.4, 2000)) * p.pullStrength * falloff;
          p.vx += nx * repelAccel * dt;
          p.vy += ny * repelAccel * dt;

          // Subtle directional wake when sweeping quickly through the ring
          p.vx += pointer.vx * 0.03 * p.pullStrength * falloff * frameScale;
          p.vy += pointer.vy * 0.03 * p.pullStrength * falloff * frameScale;
        }
      }

      // Smooth critically-damped spring return toward rotating home position (~1–1.5s settle)
      const returnMult = repelled ? 0.12 : 1.0;
      const fx = (homeX - p.x) * p.springK * returnMult;
      const fy = (homeY - p.y) * p.springK * returnMult;

      p.vx += fx * dt;
      p.vy += fy * dt;

      // Frame-rate independent damping (smooth momentum, zero jitter)
      const damp = Math.pow(repelled ? 0.90 : 0.87, frameScale);
      p.vx *= damp;
      p.vy *= damp;

      // Clamp max speed so fast cursor flicks stay graceful
      const spd = Math.hypot(p.vx, p.vy);
      if (spd > 1100) {
        const s = 1100 / spd;
        p.vx *= s;
        p.vy *= s;
      }

      p.x += p.vx * dt;
      p.y += p.vy * dt;

      // Track moving-stream brightness boost (fades smoothly back at rest)
      const targetEnergy = Math.min(1, spd / 240);
      p.streamEnergy += (targetEnergy - p.streamEnergy) * Math.min(1, 6 * dt);
    }

    // Decay pointer velocity smoothly between move events
    pointer.vx *= Math.pow(0.82, frameScale);
    pointer.vy *= Math.pow(0.82, frameScale);
  }

  /* ------------------------------------------------------------------------
     Render
     ------------------------------------------------------------------------ */
  function drawFrame() {
    ctx.clearRect(0, 0, width, height);

    const baseRgb = isDarkCanvas ? COLOR_DARK_RING : COLOR_LIGHT_RING;

    // 1. Ambient dots (small, faint, never intrusive)
    for (let i = 0; i < ambientParticles.length; i++) {
      const a = ambientParticles[i];
      ctx.fillStyle = a.isNeon
        ? `rgba(${COLOR_NEON}, ${a.alpha.toFixed(3)})`
        : `rgba(${baseRgb}, ${a.alpha.toFixed(3)})`;
      ctx.beginPath();
      ctx.arc(a.x, a.y, a.size, 0, Math.PI * 2);
      ctx.fill();
    }

    // 2. Hero ring dots (only when hero is in or near viewport)
    if (!hero.visible) return;

    // Pass A: Neutral ring dots (no shadowBlur for crisp 60fps performance)
    for (let i = 0; i < ringParticles.length; i++) {
      const p = ringParticles[i];
      if (p.isNeon) continue;
      const fade = textFadeFactor(p.x, p.y);
      const alpha = Math.min(0.95, (p.baseAlpha + p.streamEnergy * 0.24) * fade);
      ctx.fillStyle = `rgba(${baseRgb}, ${alpha.toFixed(3)})`;
      ctx.beginPath();
      ctx.arc(p.x, p.y, p.size, 0, Math.PI * 2);
      ctx.fill();
    }

    // Pass B: ~10% Neon #CCFF00 dots with a very small, restrained glow
    ctx.save();
    ctx.shadowColor = 'rgba(204, 255, 0, 0.55)';
    ctx.shadowBlur = 4;
    for (let i = 0; i < ringParticles.length; i++) {
      const p = ringParticles[i];
      if (!p.isNeon) continue;
      const fade = textFadeFactor(p.x, p.y);
      const alpha = Math.min(1, (p.baseAlpha + p.streamEnergy * 0.28) * fade);
      ctx.fillStyle = `rgba(${COLOR_NEON}, ${alpha.toFixed(3)})`;
      ctx.beginPath();
      ctx.arc(p.x, p.y, p.size, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.restore();
  }

  /* ------------------------------------------------------------------------
     Loop & Lifecycle
     ------------------------------------------------------------------------ */
  function tick(now) {
    if (document.hidden || reducedMotion) {
      rafId = 0;
      return;
    }
    const dt = lastFrameTime ? Math.min((now - lastFrameTime) / 1000, 0.05) : 1 / 60;
    lastFrameTime = now;

    step(dt, now);
    drawFrame();
    rafId = window.requestAnimationFrame(tick);
  }

  function startLoop() {
    if (reducedMotion) {
      drawFrame();
      return;
    }
    if (!rafId && !document.hidden) {
      lastFrameTime = 0;
      rafId = window.requestAnimationFrame(tick);
    }
  }

  function stopLoop() {
    if (rafId) {
      window.cancelAnimationFrame(rafId);
      rafId = 0;
    }
  }

  /* ------------------------------------------------------------------------
     Event Listeners
     ------------------------------------------------------------------------ */
  function onPointerPosition(x, y) {
    const now = performance.now();
    const dt = Math.max(0.008, (now - pointer.lastMoveTime) / 1000);
    if (pointer.active) {
      pointer.vx = (x - pointer.x) / dt;
      pointer.vy = (y - pointer.y) / dt;
    }
    pointer.x = x;
    pointer.y = y;
    pointer.active = true;
    pointer.lastMoveTime = now;
  }

  window.addEventListener('pointermove', (e) => {
    if (e.pointerType === 'touch' || reducedMotion) return;
    isTouch = false;
    onPointerPosition(e.clientX, e.clientY);
  }, { passive: true });

  window.addEventListener('mousemove', (e) => {
    if (isTouch || reducedMotion) return;
    onPointerPosition(e.clientX, e.clientY);
  }, { passive: true });

  window.addEventListener('pointerleave', () => {
    pointer.active = false;
  }, { passive: true });

  document.addEventListener('pointerout', (e) => {
    if (!e.relatedTarget) pointer.active = false;
  }, { passive: true });

  window.addEventListener('touchstart', (e) => {
    isTouch = true;
    pointer.active = false;
    if (reducedMotion || !hero.visible) return;
    const t = e.touches[0];
    if (t) {
      ripple.originX = t.clientX;
      ripple.originY = t.clientY;
    }
    ripple.strength = Math.min(1, ripple.strength + 0.75);
  }, { passive: true });

  let lastScrollY = window.scrollY;
  window.addEventListener('scroll', () => {
    measureHero();
    if (isTouch && !reducedMotion && hero.visible) {
      const delta = Math.abs(window.scrollY - lastScrollY);
      if (delta > 6) {
        ripple.strength = Math.min(0.85, ripple.strength + Math.min(delta / 180, 0.35));
      }
    }
    lastScrollY = window.scrollY;
    if (reducedMotion) drawFrame();
  }, { passive: true });

  window.addEventListener('resize', resize, { passive: true });

  document.addEventListener('visibilitychange', () => {
    if (document.hidden) {
      stopLoop();
    } else {
      startLoop();
    }
  });

  if (typeof reduceMotionQuery.addEventListener === 'function') {
    reduceMotionQuery.addEventListener('change', (e) => {
      reducedMotion = e.matches;
      if (reducedMotion) {
        stopLoop();
        resize();
      } else {
        startLoop();
      }
    });
  }

  /* Boot */
  resize();
  startLoop();
})();
