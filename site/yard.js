// The 3D scene behind the page: a small rail yard on the deck of an open
// laptop. A link leaves an app, stops at the switch, and runs to the key that
// was picked. Scrolling moves the camera from one station to the next.
//
// Everything is built here from simple shapes. Nothing is downloaded except
// Three.js, which is served from this site (see vendor/).

import * as THREE from "./vendor/three.module.min.js";

const LINK = 0xffb938;
const SIGNALS = { wait: LINK, ok: 0x3ddc84, danger: 0xff5a5f };

// The keys at the end of the lines, from left to right. "Esc" drops the link.
const KEYS = [
  { label: "1", x: -11.8, z: -11.4, color: 0x35c2b4 },
  { label: "2", x: -5.9, z: -12.5, color: 0xf0569f },
  { label: "3", x: 0, z: -13, color: 0x58b4ff },
  { label: "4", x: 5.9, z: -12.5, color: 0xa584ff },
  { label: "Esc", x: 11.8, z: -11.4, color: 0xdfe6ff },
];
export const ESC = KEYS.length - 1;

// One camera station per section: position, target, lens, and how far the view
// moves sideways (as a share of the width) to leave room for the text.
const STATIONS = {
  hero: { p: [0, 18.5, 36], t: [0, 0.6, -4], fov: 33, side: 0.19 },
  address: { p: [-5.5, 4.2, 21], t: [0.4, 2.6, 6], fov: 38, side: 0.2 },
  profiles: { p: [5, 16, 17], t: [1, 0.4, -9], fov: 41, side: -0.29 },
  remember: { p: [-6.5, 8, 10.5], t: [1, 0.4, 0.5], fov: 44, side: 0.19 },
  decline: { p: [6.5, 7, 4.5], t: [11.4, 0.8, -10], fov: 42, side: -0.2 },
  private: { p: [-42, 42, 74], t: [0, 3, -2], fov: 34, side: 0.18 },
};

const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
const ease = (t) => t * t * (3 - 2 * t);
const v3 = (x, y, z) => new THREE.Vector3(x, y, z);

/** Draws on a canvas and returns it as a texture. */
function texture(width, height, draw) {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  draw(canvas.getContext("2d"), width, height);
  const map = new THREE.CanvasTexture(canvas);
  map.colorSpace = THREE.SRGBColorSpace;
  map.anisotropy = 8;
  return map;
}

/** A rounded block. `taper` makes the top smaller than the base, like a key. */
function block(w, d, h, radius, taper = 1) {
  const corner = 10, round = 5, bevel = Math.min(0.24, h / 3), positions = [], index = [];
  // Rings from the base up, each pulled in by `inset`, then a lid.
  const rings = [[0, 0]];
  for (let i = 0; i <= round; i++) {
    const turn = (i / round) * (Math.PI / 2);
    rings.push([h - bevel + Math.sin(turn) * bevel, bevel * (1 - Math.cos(turn))]);
  }
  rings.push([h, bevel + 0.08]);
  const around = 4 * (corner + 1);
  for (const [y, inset] of rings) {
    const k = 1 - (1 - taper) * (y / h);
    for (let c = 0; c < 4; c++) {
      const cx = (c === 0 || c === 3 ? 1 : -1) * (w / 2 - radius), cz = (c < 2 ? 1 : -1) * (d / 2 - radius);
      for (let i = 0; i <= corner; i++) {
        const turn = ((c + i / corner) * Math.PI) / 2, r = Math.max(0.01, radius - inset);
        positions.push((cx + Math.cos(turn) * r) * k, y, (cz + Math.sin(turn) * r) * k);
      }
    }
  }
  for (let ring = 0; ring < rings.length - 1; ring++) {
    for (let i = 0; i < around; i++) {
      const a = ring * around + i, b = ring * around + ((i + 1) % around);
      index.push(a, a + around, b, b, a + around, b + around);
    }
  }
  const lid = (rings.length - 1) * around, middle = positions.length / 3;
  positions.push(0, h, 0);
  for (let i = 0; i < around; i++) index.push(middle, lid + ((i + 1) % around), lid + i);
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.setIndex(index);
  geometry.computeVertexNormals();
  return geometry;
}

/** A flat strip that follows a curve, for the rails and the lit line. */
function strip(curve, offset, width, height, y) {
  const steps = 60, positions = [], index = [];
  for (let i = 0; i <= steps; i++) {
    const p = curve.getPointAt(i / steps), t = curve.getTangentAt(i / steps);
    const nx = -t.z, nz = t.x;
    for (const [side, up] of [[-1, 0], [-1, 1], [1, 1], [1, 0]]) {
      const o = offset + (side * width) / 2;
      positions.push(p.x + nx * o, y + up * height, p.z + nz * o);
    }
    if (i < steps) {
      for (let j = 0; j < 3; j++) {
        const a = i * 4 + j, b = a + 1, c = a + 4, d = a + 5;
        index.push(a, b, c, b, d, c);
      }
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.setIndex(index);
  geometry.computeVertexNormals();
  return geometry;
}

/**
 * Builds the yard on `canvas`. `on.waiting(app)` runs when a link stops at the
 * switch, and `on.arrived(key)` when it reaches a key.
 */
export function createYard(canvas, { still = false, on = {} } = {}) {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, powerPreference: "low-power" });
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;

  const scene = new THREE.Scene();
  const night = new THREE.Color(0x122a94);
  scene.background = night;
  scene.fog = new THREE.Fog(night, 80, 220);
  const camera = new THREE.PerspectiveCamera(34, 1, 0.5, 300);

  scene.add(new THREE.HemisphereLight(0xa9c0ff, 0x1a2f9c, 1.5));
  const sun = new THREE.DirectionalLight(0xffffff, 2.1);
  sun.position.set(-16, 30, 14);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  Object.assign(sun.shadow.camera, { left: -26, right: 26, top: 26, bottom: -26, near: 5, far: 80 });
  sun.shadow.bias = -0.0006;
  sun.shadow.normalBias = 0.04;
  scene.add(sun);

  const add = (geometry, material, parent = scene, { cast = true, receive = true } = {}) => {
    const mesh = new THREE.Mesh(geometry, material);
    mesh.castShadow = cast;
    mesh.receiveShadow = receive;
    parent.add(mesh);
    return mesh;
  };
  const matte = (color, extra) => new THREE.MeshStandardMaterial({ color, roughness: 0.75, metalness: 0, ...extra });
  const white = matte(0xeef2ff, { roughness: 0.5 });

  // --- The laptop: a deck with a screen standing behind it ----------------

  add(block(42, 46, 1.4, 2.4), matte(0x2747cf)).position.y = -1.42;
  const lid = new THREE.Group();
  lid.position.set(0, -0.6, -22.6);
  lid.rotation.x = -0.24;
  scene.add(lid);
  const shell = add(block(42, 27, 0.9, 2), matte(0x1d38ae), lid);
  shell.rotation.x = Math.PI / 2;
  shell.position.set(0, 13.5, -0.9);
  const glow = texture(512, 330, (c, w, h) => {
    const sky = c.createLinearGradient(0, 0, 0, h);
    sky.addColorStop(0, "#1a36b0");
    sky.addColorStop(0.5, "#2f55e0");
    sky.addColorStop(1, "#7ea2ff");
    c.fillStyle = sky;
    c.fillRect(0, 0, w, h);
  });
  const panel = add(new THREE.PlaneGeometry(39, 24.2), new THREE.MeshBasicMaterial({ map: glow }), lid, { cast: false, receive: false });
  panel.position.set(0, 13.6, 0.04);

  // --- Lines --------------------------------------------------------------

  const SWITCH = v3(0, 0, 4.5), GATE = v3(0, 0, 10);
  const APPS = [
    { name: "Chat", x: -9, color: 0xf0569f },
    { name: "Mail", x: 0, color: 0x35c2b4 },
    { name: "Docs", x: 9, color: 0xa584ff },
  ];
  const rail = matte(0xd6e0ff, { roughness: 0.35 });
  const sleepers = [];
  const layTrack = (curve) => {
    for (const side of [-0.42, 0.42]) add(strip(curve, side, 0.13, 0.16, 0.08), rail);
    const count = Math.round(curve.getLength() / 0.95);
    for (let i = 0; i <= count; i++) {
      sleepers.push([curve.getPointAt(i / count), curve.getTangentAt(i / count)]);
    }
  };
  const feeders = APPS.map((app) => {
    const curve = app.x
      ? new THREE.CubicBezierCurve3(v3(app.x, 0, 17.4), v3(app.x, 0, 13), v3(0, 0, 14.5), GATE)
      : new THREE.LineCurve3(v3(0, 0, 17.4), GATE);
    layTrack(curve);
    return curve;
  });
  const trunk = new THREE.LineCurve3(GATE, SWITCH);
  layTrack(trunk);
  const branches = KEYS.map(({ x, z }) => {
    const end = v3(x, 0, z + 2.5);
    const curve = x
      ? new THREE.CubicBezierCurve3(SWITCH, v3(0, 0, -2.5), v3(x, 0, 0.5), end)
      : new THREE.LineCurve3(SWITCH, end);
    layTrack(curve);
    return curve;
  });
  const wood = new THREE.InstancedMesh(new THREE.BoxGeometry(1.5, 0.1, 0.3), matte(0x162c91), sleepers.length);
  const helper = new THREE.Object3D();
  sleepers.forEach(([p, t], i) => {
    helper.position.set(p.x, 0.04, p.z);
    helper.rotation.y = Math.atan2(t.x, t.z);
    helper.updateMatrix();
    wood.setMatrixAt(i, helper.matrix);
  });
  wood.receiveShadow = true;
  scene.add(wood);

  // --- Apps, where links start --------------------------------------------

  const drawApp = {
    Chat: (c) => { c.beginPath(); c.roundRect(58, 66, 140, 96, 28); c.fill(); c.beginPath(); c.moveTo(88, 150); c.lineTo(88, 200); c.lineTo(136, 156); c.fill(); },
    Mail: (c) => { c.lineWidth = 16; c.lineJoin = "round"; c.beginPath(); c.roundRect(54, 74, 148, 108, 14); c.moveTo(60, 84); c.lineTo(128, 138); c.lineTo(196, 84); c.stroke(); },
    Docs: (c) => { c.lineWidth = 16; c.lineCap = "round"; c.beginPath(); for (const [y, x] of [[80, 190], [112, 190], [144, 190], [176, 140]]) { c.moveTo(66, y); c.lineTo(x, y); } c.stroke(); },
  };
  for (const { name, x, color } of APPS) {
    add(block(3.5, 3.5, 0.9, 0.8), matte(color, { roughness: 0.5 })).position.set(x, 0, 19.2);
    const map = texture(256, 256, (c) => { c.fillStyle = c.strokeStyle = "#fff"; drawApp[name](c); });
    const icon = add(new THREE.PlaneGeometry(2.9, 2.9), new THREE.MeshBasicMaterial({ map, transparent: true }), scene, { cast: false, receive: false });
    icon.rotation.x = -Math.PI / 2;
    icon.position.set(x, 0.92, 19.2);
  }

  // --- Keys, where links end ----------------------------------------------

  const keyShape = block(4.7, 4.5, 1.7, 0.8, 0.8);
  const keys = KEYS.map(({ label, x, z, color }, i) => {
    const group = new THREE.Group();
    group.position.set(x, 0, z);
    scene.add(group);
    const plate = add(block(5.5, 5.3, 0.3, 1), matte(color, { roughness: 0.5 }), group);
    const cap = new THREE.Group();
    cap.position.y = 0.3;
    cap.rotation.x = 0.13;
    group.add(cap);
    const material = white.clone();
    material.emissive = new THREE.Color(color);
    material.emissiveIntensity = 0;
    add(keyShape, material, cap).userData.key = i;
    const map = texture(256, 256, (c) => {
      c.fillStyle = "#14206b";
      c.textAlign = "center";
      c.textBaseline = "middle";
      c.font = `800 ${label.length > 1 ? 104 : 190}px Overpass, "Segoe UI", sans-serif`;
      c.fillText(label, 128, 140);
    });
    const face = add(new THREE.PlaneGeometry(3.2, 3.2), new THREE.MeshBasicMaterial({ map, transparent: true }), cap, { cast: false, receive: false });
    face.rotation.x = -Math.PI / 2;
    face.position.y = 1.715;
    const lit = new THREE.MeshBasicMaterial({ color, transparent: true, opacity: 0 });
    add(strip(branches[i], 0, 0.34, 0.02, 0.1), lit, scene, { cast: false, receive: false });
    return { group, cap, plate, material, lit, press: 0, active: 0, held: false, dip: 0 };
  });

  // --- Signal gate ---------------------------------------------------------

  const gate = new THREE.Group();
  gate.position.set(0, 0, GATE.z - 2);
  scene.add(gate);
  for (const x of [-1.9, 1.9]) add(block(0.42, 0.42, 4, 0.12), white, gate).position.x = x;
  add(block(4.9, 0.5, 0.5, 0.12), white, gate).position.y = 3.9;
  const head = add(block(2.1, 0.6, 2.1, 0.3), matte(0x14206b), gate);
  head.position.y = 2.95;
  const lampMaterial = new THREE.MeshBasicMaterial({ color: LINK });
  const lamp = add(new THREE.CircleGeometry(0.68, 40), lampMaterial, gate, { cast: false, receive: false });
  lamp.position.set(0, 4, 0.54);
  const halo = texture(128, 128, (c) => {
    const g = c.createRadialGradient(64, 64, 0, 64, 64, 64);
    g.addColorStop(0, "rgba(255,255,255,.45)");
    g.addColorStop(0.35, "rgba(255,255,255,.22)");
    g.addColorStop(1, "rgba(255,255,255,0)");
    c.fillStyle = g;
    c.fillRect(0, 0, 128, 128);
  });
  const haloSprite = (color, size, parent) => {
    const sprite = new THREE.Sprite(new THREE.SpriteMaterial({ map: halo, color, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending }));
    sprite.scale.setScalar(size);
    parent.add(sprite);
    return sprite;
  };
  const lampHalo = haloSprite(LINK, 3.4, gate);
  lampHalo.position.set(0, 4, 0.8);

  // --- Switch: the arm points down the chosen line -------------------------

  const pivot = new THREE.Group();
  pivot.position.set(2.5, 0, SWITCH.z);
  scene.add(pivot);
  add(new THREE.CylinderGeometry(0.95, 1.1, 0.5, 40), white, pivot).position.y = 0.25;
  const arm = new THREE.Group();
  arm.position.y = 0.55;
  pivot.add(arm);
  const arrow = new THREE.Shape();
  arrow.moveTo(-0.16, -0.7).lineTo(-0.16, 1).lineTo(-0.55, 1).lineTo(0, 1.8).lineTo(0.55, 1).lineTo(0.16, 1).lineTo(0.16, -0.7);
  const armMaterial = matte(LINK, { roughness: 0.5, emissive: LINK, emissiveIntensity: 0.25 });
  add(new THREE.ExtrudeGeometry(arrow, { depth: 0.18, bevelEnabled: false }).rotateX(-Math.PI / 2), armMaterial, arm);

  // --- Links ---------------------------------------------------------------

  const linkShape = new THREE.CapsuleGeometry(0.34, 1, 8, 20).rotateX(Math.PI / 2);
  const makeLink = () => {
    const group = new THREE.Group();
    group.visible = false;
    scene.add(group);
    const body = add(linkShape, new THREE.MeshBasicMaterial({ color: LINK }), group, { receive: false });
    body.position.y = 0.62;
    const aura = haloSprite(LINK, 3.2, group);
    aura.position.y = 0.7;
    return { group, body, aura, live: false };
  };
  const links = Array.from({ length: 7 }, makeLink);
  const bulb = new THREE.PointLight(LINK, 12, 9, 1.8);
  scene.add(bulb);

  // --- What the links do ---------------------------------------------------

  // "wait": one link at a time, held at the switch until pick() is called.
  // "check": held at the gate until the signal is green.
  // "flow": links keep coming, each to a key from `route`.
  let mode = "wait", route = [0], signal = "wait", nextApp = 0, nextRoute = 0, sinceLast = 9, aim = 0;
  // A link that was picked by hand runs fast, so the answer comes right away.
  const SPEED = 9, ARRIVING = 15, PICKED = 30;

  const length = (link) => [feeders[link.app].getLength(), trunk.getLength(), link.key < 0 ? 0 : branches[link.key].getLength()];
  const placeLink = (link) => {
    const [a, b, c] = length(link);
    let curve = feeders[link.app], u = link.at / a;
    if (link.at > a) { curve = trunk; u = (link.at - a) / b; }
    if (link.at > a + b && c) { curve = branches[link.key]; u = (link.at - a - b) / c; }
    u = clamp(u, 0, 1);
    curve.getPointAt(u, link.group.position);
    const t = curve.getTangentAt(u);
    link.group.rotation.y = Math.atan2(t.x, t.z);
  };
  const send = (key = -1) => {
    const link = links.find((l) => !l.live);
    if (!link) return null;
    Object.assign(link, { live: true, app: nextApp, key, at: 0, speed: 0, stopped: false, fast: false, fade: 0 });
    nextApp = (nextApp + 1) % APPS.length;
    link.group.visible = true;
    placeLink(link);
    sinceLast = 0;
    return link;
  };
  const waiting = () => links.find((l) => l.live && l.key < 0);

  function arrive(link) {
    link.live = false;
    link.group.visible = false;
    keys[link.key].press = 1;
    on.arrived?.(link.key);
  }

  function stepLinks(dt) {
    sinceLast += dt;
    if (mode === "flow") {
      if (sinceLast > 1.5) send(route[nextRoute++ % route.length]);
      const held = waiting();
      if (held) held.key = route[nextRoute++ % route.length];
    } else if (!waiting() && sinceLast > 0.3 && !links.some((l) => l.live && l.key >= 0)) {
      send();
    }
    for (const link of links) {
      if (!link.live) continue;
      const [a, b, c] = length(link);
      let stop = Infinity;
      if (mode === "check" && signal !== "ok" && link.at <= a) stop = a - 0.6;
      else if (link.key < 0) stop = a + b - 1.2;
      const room = stop - link.at;
      const goal = room <= 0.02 ? 0 : Math.min(link.fast ? PICKED : mode === "wait" ? ARRIVING : SPEED, room * 5 + 0.2);
      link.speed += (goal - link.speed) * Math.min(1, dt * (goal < link.speed ? 14 : link.fast ? 12 : 3.5));
      link.at = Math.min(link.at + link.speed * dt, Math.max(stop, link.at));
      if (room < 0.1 && !link.stopped) {
        link.stopped = true;
        if (link.key < 0) on.waiting?.(APPS[link.app].name);
      }
      if (mode === "check" && link.key < 0 && signal === "ok" && link.at > a) link.key = 1;
      placeLink(link);
      if (link.key >= 0 && link.at >= a + b + c) arrive(link);
    }
  }

  const aimAt = (key) => { aim = Math.atan2(-KEYS[key].x, SWITCH.z - KEYS[key].z); };

  function stepParts(dt) {
    const settled = still || !running;
    const k = settled ? 1 : 1 - Math.exp(-dt * 9);
    let lead = null;
    for (const link of links) {
      if (link.live && (!lead || link.at > lead.at)) lead = link;
      if (link.live) {
        link.fade = Math.min(1, link.fade + dt * 4);
        link.body.scale.setScalar(ease(link.fade));
        link.aura.material.opacity = link.fade;
      }
    }
    bulb.visible = Boolean(lead);
    if (lead) bulb.position.copy(lead.group.position).setY(1.5);
    keys.forEach((key, i) => {
      const running = links.some((l) => l.live && l.key === i) ? 1 : 0;
      key.active += (running - key.active) * k;
      key.press = Math.max(0, key.press - dt * 1.6);
      // Down at once when pressed, and back up when let go.
      const down = key.held || key.press > 0.72 ? 1 : 0;
      key.dip += (down - key.dip) * (settled ? 1 : 1 - Math.exp(-dt * (down ? 45 : 14)));
      key.cap.position.y = 0.3 - key.dip * 0.85;
      key.material.emissiveIntensity = Math.max(key.press * 0.75, key.dip * 0.6, key.active * 0.2);
      key.lit.opacity = Math.max(key.active, key.press) * 0.95;
    });
    if (lead && lead.key >= 0 && !lead.fast) aimAt(lead.key);
    arm.rotation.y += (aim - arm.rotation.y) * (settled ? 1 : 1 - Math.exp(-dt * 18));
    const color = SIGNALS[mode === "check" ? signal : lead && lead.key >= 0 ? "ok" : "wait"];
    lampMaterial.color.lerp(tint.set(color), k);
    lampHalo.material.color.copy(lampMaterial.color);
  }
  const tint = new THREE.Color();

  // --- Camera --------------------------------------------------------------

  const names = Object.keys(STATIONS);
  const all = Object.values(STATIONS);
  const spline = (key) => new THREE.CatmullRomCurve3(all.map((s) => v3(...s[key])), false, "catmullrom", 0.35);
  const eyes = spline("p"), targets = spline("t");
  const eye = v3(), target = v3(), back = v3(), pointer = { x: 0, y: 0, sx: 0, sy: 0 };
  let last = 0, running = false, frames = 0, slow = 0;
  let width = 1, height = 1, goal = 0, now = 0, intro = still ? 1 : 0;

  function stepCamera(dt) {
    now = still ? Math.round(goal) : !running ? goal : now + (goal - now) * (1 - Math.exp(-dt * 5));
    intro = Math.min(1, intro + dt / 2.2);
    const last = all.length - 1;
    // Settle at each station, and travel between them.
    const from = clamp(Math.floor(now), 0, last - 1), f = ease(clamp(now - from, 0, 1));
    const u = (from + f) / last, a = all[from], b = all[from + 1];
    eyes.getPoint(u, eye);
    targets.getPoint(u, target);
    // A tall screen shows less of the width, so step back to fit the yard.
    const tall = clamp((1.5 - width / height) / 1.05, 0, 1);
    back.subVectors(eye, target).multiplyScalar(tall * (1.15 - 0.53 * clamp(now, 0, 1)));
    eye.add(back);
    const start = (1 - ease(intro)) * 0.35;
    eye.add(back.subVectors(eye, target).multiplyScalar(start));
    pointer.sx += (pointer.x - pointer.sx) * Math.min(1, dt * 3);
    pointer.sy += (pointer.y - pointer.sy) * Math.min(1, dt * 3);
    eye.x += pointer.sx * 0.9;
    eye.y -= pointer.sy * 0.5;
    camera.position.copy(eye);
    camera.lookAt(target);
    camera.fov = a.fov + (b.fov - a.fov) * f;
    const wide = width >= 960;
    const side = wide ? a.side + (b.side - a.side) * f : 0;
    // On a phone the text is above the yard first, and below it from then on.
    const lift = wide ? 0 : -0.2 + 0.4 * clamp(now, 0, 1);
    camera.setViewOffset(width, height, -side * width, lift * height, width, height);
  }

  function resize() {
    width = canvas.clientWidth || 1;
    height = canvas.clientHeight || 1;
    renderer.setPixelRatio(slow > 45 ? 1 : Math.min(window.devicePixelRatio || 1, width < 960 ? 1.75 : 2));
    renderer.setSize(width, height, false);
    camera.aspect = width / height;
    draw(0);
  }

  // --- Loop ----------------------------------------------------------------

  function draw(dt) {
    stepParts(dt);
    stepCamera(dt);
    renderer.render(scene, camera);
  }
  const frame = (time) => {
    const dt = Math.min(0.05, last ? (time - last) / 1000 : 0.016);
    // On a computer that can't keep up, draw fewer pixels.
    if (last && frames < 90) {
      frames += 1;
      if (time - last > 30) slow += 1;
      if (frames === 90 && slow > 45) { renderer.setPixelRatio(1); renderer.setSize(width, height, false); }
    }
    last = time;
    stepLinks(dt);
    draw(dt);
  };

  const ray = new THREE.Raycaster();
  const yard = {
    names,
    resize,
    /** Where the page is: 0 is the first station, 1 the second, and so on. */
    travel(progress) {
      goal = clamp(progress, 0, names.length - 1);
      if (!running) draw(0);
    },
    run(yes) {
      if (yes === running) return;
      running = yes;
      last = 0;
      renderer.setAnimationLoop(yes ? frame : null);
    },
    look(x, y) { pointer.x = x; pointer.y = y; },
    setMode(next, keysToUse = [0]) { mode = next; route = keysToUse; nextRoute = 0; },
    setSignal(next) { signal = next; if (!running) draw(0); },
    /** Shows a key as held down until it is let go. */
    hold(key, yes) {
      if (keys[key].held === yes) return;
      keys[key].held = yes;
      if (!running) draw(0);
    },
    /** Sends a link to a key now, wherever the last one is. */
    pick(key) {
      aimAt(key);
      if (still || !running) {
        // Nothing moves here, so show the result: the line lit up to its key.
        for (const k of keys) k.press = 0;
        const link = links.find((l) => l.live) ?? send(key);
        link.key = key;
        link.at = length(link).reduce((x, y) => x + y) - 2.4;
        link.fade = 1;
        placeLink(link);
        draw(0);
        on.arrived?.(key);
        return;
      }
      keys[key].press = keys[key].active = 1;
      // Use the link that is waiting or on its way. If there is none, start one
      // at the gate, so that every press sends a link.
      let link = waiting();
      if (!link) {
        link = send(key);
        if (!link) return; // Seven are running already.
        link.at = feeders[link.app].getLength() + 0.1;
      }
      Object.assign(link, { key, fast: true, speed: Math.max(link.speed, 14) });
    },
    /** The key under a point of the screen, or -1. */
    keyAt(x, y) {
      ray.setFromCamera(new THREE.Vector2((x / width) * 2 - 1, 1 - (y / height) * 2), camera);
      const hit = ray.intersectObjects(keys.map((k) => k.cap), true).find((h) => h.object.userData.key !== undefined);
      return hit ? hit.object.userData.key : -1;
    },
    /** Moves everything on by `seconds` at once. */
    skip(seconds) {
      for (let t = 0; t < seconds; t += 0.03) stepLinks(0.03);
      for (let t = 0; t < seconds; t += 0.03) { stepParts(0.03); stepCamera(0.03); }
      draw(0);
    },
  };
  if (still) { send(); for (let i = 0; i < 200; i++) stepLinks(0.03); links[0].fade = 1; }
  resize();
  return yard;
}
