/* ==========================================================================
   BareFrame — Full-Screen Interactive Dot Grid & Constellation (Canvas 2D)
   - Architectural dot-matrix grid matching BareFrame's Doto display aesthetic
   - Dots smoothly part/move away from the cursor everywhere on the page
   - Subtle ripple wave & delicate constellation links on displaced dots
   - Click / tap triggers a clean outward radial ripple across the grid
   - DPR capped at 2, pauses when tab hidden, static grid on prefers-reduced-motion
   ========================================================================== */

(() => {
  'use strict';

  /* ------------------------------------------------------------------------
     Tunable Constants
     ------------------------------------------------------------------------ */
  const GRID_SPACING = 34;      // px between grid dots (desktop)
  const MOBILE_SPACING = 40;    // px between grid dots (mobile)
  const CURSOR_RADIUS = 190;    // px — radius where dots move away from cursor
  const MAX_PUSH = 52;          // px — max displacement away from cursor
  const NEON_RATIO = 0.09;      // ~9% of dots accented in neon #CBFF00
  const LINK_RADIUS = 62;       // px — constellation link distance for disturbed dots

  /* Palette (Cool Slate #1B2330 canvas · light slate dots · Signal Orange #F96A1B · Cobalt Blue #3B82F6) */
  const COLOR_DOT = '180, 198, 226';    // soft cool slate-blue dot
  const COLOR_NEON = '249, 106, 27';    // #F96A1B Signal Orange
  const COLOR_LINK = '59, 130, 246';    // #3B82F6 Cobalt Blue constellation lines

  const canvas = document.getElementById('particle-canvas');
  if (!canvas) return;
  const ctx = canvas.getContext('2d', { alpha: true });
  if (!ctx) return;

  const reduceMotionQuery = window.matchMedia('(prefers-reduced-motion: reduce)');
  let reducedMotion = reduceMotionQuery.matches;

  let width = 0;
  let height = 0;
  let dpr = 1;
  let cols = 0;
  let rows = 0;
  let dots = [];

  const pointer = {
    x: -9999,
    y: -9999,
    active: false,
  };

  /* Active outward click/tap ripples */
  const ripples = [];

  let rafId = 0;
  let lastTime = 0;
  let elapsed = 0;

  /* ------------------------------------------------------------------------
     Grid Construction
     ------------------------------------------------------------------------ */
  function buildGrid() {
    const spacing = width < 640 ? MOBILE_SPACING : GRID_SPACING;
    cols = Math.ceil(width / spacing) + 1;
    rows = Math.ceil(height / spacing) + 1;
    const offsetX = (width - (cols - 1) * spacing) * 0.5;
    const offsetY = (height - (rows - 1) * spacing) * 0.5;

    dots = new Array(cols * rows);
    let idx = 0;
    for (let r = 0; r < rows; r++) {
      for (let c = 0; c < cols; c++) {
        const hx = offsetX + c * spacing;
        const hy = offsetY + r * spacing;
        // Deterministic pseudo-random accent distribution so resize stays calm
        const hash = Math.sin(c * 127.1 + r * 311.7) * 43758.5453;
        const frac = hash - Math.floor(hash);
        const isNeon = frac < NEON_RATIO;
        dots[idx++] = {
          hx,
          hy,
          x: hx,
          y: hy,
          vx: 0,
          vy: 0,
          baseSize: isNeon ? 2.1 : 1.55,
          baseAlpha: isNeon ? 0.58 : 0.24 + (frac * 0.14),
          isNeon,
          energy: 0, // 0..1 displacement intensity
        };
      }
    }
  }

  function resize() {
    dpr = Math.min(window.devicePixelRatio || 1, 2);
    width = window.innerWidth;
    height = window.innerHeight;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    buildGrid();
    if (reducedMotion) draw();
  }

  /* ------------------------------------------------------------------------
     Physics Step (Smooth Spring + Cursor Repulsion + Ripples)
     ------------------------------------------------------------------------ */
  function step(dt) {
    elapsed += dt;

    // Advance & prune ripples
    for (let i = ripples.length - 1; i >= 0; i--) {
      const rp = ripples[i];
      rp.radius += 520 * dt;
      rp.strength *= Math.pow(0.24, dt);
      if (rp.strength < 0.02 || rp.radius > Math.max(width, height) * 1.2) {
        ripples.splice(i, 1);
      }
    }

    const stiffness = 120; // spring stiffness back to target
    const damping = Math.pow(0.80, dt * 60);
    const hasCursor = pointer.active;
    const rSqMax = CURSOR_RADIUS * CURSOR_RADIUS;

    for (let i = 0; i < dots.length; i++) {
      const d = dots[i];

      // Target starts at grid home + very subtle slow breathing wave
      let tx = d.hx + Math.sin(elapsed * 0.65 + d.hy * 0.012) * 1.4;
      let ty = d.hy + Math.cos(elapsed * 0.55 + d.hx * 0.012) * 1.4;

      // 1. Cursor repulsion — smoothly push target away from cursor
      if (hasCursor) {
        const dx = d.hx - pointer.x;
        const dy = d.hy - pointer.y;
        const distSq = dx * dx + dy * dy;
        if (distSq < rSqMax && distSq > 0.001) {
          const dist = Math.sqrt(distSq);
          const falloff = 1 - dist / CURSOR_RADIUS;
          const ease = falloff * falloff * (3 - 2 * falloff); // smoothstep
          const push = ease * MAX_PUSH;
          tx += (dx / dist) * push;
          ty += (dy / dist) * push;
        }
      }

      // 2. Outward radial ripples on click / tap
      for (let r = 0; r < ripples.length; r++) {
        const rp = ripples[r];
        const dx = d.hx - rp.x;
        const dy = d.hy - rp.y;
        const dist = Math.hypot(dx, dy);
        const band = Math.abs(dist - rp.radius);
        if (band < 75 && dist > 1) {
          const wave = Math.cos((band / 75) * Math.PI * 0.5) * rp.strength * 28;
          tx += (dx / dist) * wave;
          ty += (dy / dist) * wave;
        }
      }

      // Smooth spring toward target with momentum + zero jitter
      d.vx += (tx - d.x) * stiffness * dt;
      d.vy += (ty - d.y) * stiffness * dt;
      d.vx *= damping;
      d.vy *= damping;
      d.x += d.vx * dt;
      d.y += d.vy * dt;

      // Track displacement energy for brightness & constellation links
      const disp = Math.hypot(d.x - d.hx, d.y - d.hy);
      const targetEnergy = Math.min(1, Math.max(0, (disp - 2.5) / (MAX_PUSH * 0.65)));
      d.energy += (targetEnergy - d.energy) * Math.min(1, 10 * dt);
    }
  }

  /* ------------------------------------------------------------------------
     Render (Crisp Dots + Constellation Links Around Active Ripple)
     ------------------------------------------------------------------------ */
  function draw() {
    ctx.clearRect(0, 0, width, height);

    // 1. Delicate constellation lines ONLY between actively displaced neighbor dots
    ctx.lineWidth = 1;
    for (let r = 0; r < rows; r++) {
      const rowOffset = r * cols;
      for (let c = 0; c < cols; c++) {
        const d = dots[rowOffset + c];
        if (d.energy < 0.08) continue;

        // Check right neighbor
        if (c + 1 < cols) {
          const right = dots[rowOffset + c + 1];
          if (right.energy > 0.05) {
            const dist = Math.hypot(d.x - right.x, d.y - right.y);
            if (dist < LINK_RADIUS) {
              const alpha = Math.min(d.energy, right.energy) * (1 - dist / LINK_RADIUS) * 0.55;
              ctx.strokeStyle = `rgba(${COLOR_LINK}, ${alpha.toFixed(3)})`;
              ctx.beginPath();
              ctx.moveTo(d.x, d.y);
              ctx.lineTo(right.x, right.y);
              ctx.stroke();
            }
          }
        }

        // Check bottom neighbor
        if (r + 1 < rows) {
          const down = dots[rowOffset + cols + c];
          if (down.energy > 0.05) {
            const dist = Math.hypot(d.x - down.x, d.y - down.y);
            if (dist < LINK_RADIUS) {
              const alpha = Math.min(d.energy, down.energy) * (1 - dist / LINK_RADIUS) * 0.55;
              ctx.strokeStyle = `rgba(${COLOR_LINK}, ${alpha.toFixed(3)})`;
              ctx.beginPath();
              ctx.moveTo(d.x, d.y);
              ctx.lineTo(down.x, down.y);
              ctx.stroke();
            }
          }
        }
      }
    }

    // 2. Neutral dots (brighten & expand slightly as they part away from cursor)
    for (let i = 0; i < dots.length; i++) {
      const d = dots[i];
      if (d.isNeon) continue;
      const radius = d.baseSize + d.energy * 1.15;
      const alpha = Math.min(0.88, d.baseAlpha + d.energy * 0.52);
      ctx.fillStyle = d.energy > 0.45
        ? `rgba(${COLOR_LINK}, ${alpha.toFixed(3)})`
        : `rgba(${COLOR_DOT}, ${alpha.toFixed(3)})`;
      ctx.beginPath();
      ctx.arc(d.x, d.y, radius, 0, Math.PI * 2);
      ctx.fill();
    }

    // 3. ~9% Neon #CBFF00 dots with crisp subtle glow
    ctx.save();
    ctx.shadowColor = 'rgba(106, 158, 8, 0.45)';
    ctx.shadowBlur = 4;
    for (let i = 0; i < dots.length; i++) {
      const d = dots[i];
      if (!d.isNeon) continue;
      const radius = d.baseSize + d.energy * 1.3;
      const alpha = Math.min(1, d.baseAlpha + d.energy * 0.42);
      ctx.fillStyle = `rgba(${COLOR_NEON}, ${alpha.toFixed(3)})`;
      ctx.beginPath();
      ctx.arc(d.x, d.y, radius, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.restore();
  }

  /* ------------------------------------------------------------------------
     Animation Loop
     ------------------------------------------------------------------------ */
  function tick(now) {
    if (document.hidden || reducedMotion) {
      rafId = 0;
      return;
    }
    const dt = lastTime ? Math.min((now - lastTime) / 1000, 0.05) : 1 / 60;
    lastTime = now;

    step(dt);
    draw();
    rafId = window.requestAnimationFrame(tick);
  }

  function start() {
    if (reducedMotion) {
      draw();
      return;
    }
    if (!rafId && !document.hidden) {
      lastTime = 0;
      rafId = window.requestAnimationFrame(tick);
    }
  }

  function stop() {
    if (rafId) {
      window.cancelAnimationFrame(rafId);
      rafId = 0;
    }
  }

  /* ------------------------------------------------------------------------
     Events (Works on all desktops & touch-capable laptops)
     ------------------------------------------------------------------------ */
  function setPointer(x, y) {
    pointer.x = x;
    pointer.y = y;
    pointer.active = true;
  }

  window.addEventListener('pointermove', (e) => {
    if (e.pointerType === 'touch' || reducedMotion) return;
    setPointer(e.clientX, e.clientY);
  }, { passive: true });

  window.addEventListener('mousemove', (e) => {
    if (reducedMotion) return;
    setPointer(e.clientX, e.clientY);
  }, { passive: true });

  window.addEventListener('pointerleave', () => {
    pointer.active = false;
  }, { passive: true });

  document.addEventListener('pointerout', (e) => {
    if (!e.relatedTarget) pointer.active = false;
  }, { passive: true });

  window.addEventListener('pointerdown', (e) => {
    if (reducedMotion) return;
    ripples.push({ x: e.clientX, y: e.clientY, radius: 10, strength: 1 });
    if (ripples.length > 4) ripples.shift();
  }, { passive: true });

  window.addEventListener('resize', resize, { passive: true });

  document.addEventListener('visibilitychange', () => {
    if (document.hidden) stop();
    else start();
  });

  if (typeof reduceMotionQuery.addEventListener === 'function') {
    reduceMotionQuery.addEventListener('change', (e) => {
      reducedMotion = e.matches;
      if (reducedMotion) {
        stop();
        resize();
      } else {
        start();
      }
    });
  }

  resize();
  start();
})();
