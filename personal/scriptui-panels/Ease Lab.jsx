// Ease Lab: a keyframe easing panel for EffectCraft (ScriptUI).
//
// Window ▸ Ease Lab.jsx once this file is in  %APPDATA%\EffectCraft\Scripts\ScriptUI Panels\
//
// What it does
//   • Graph editor: drag the two handles of the speed curve (Shift keeps a handle flat, so only
//     its influence changes). Handles can leave the 0–1 band for overshoot / anticipation.
//   • Preset library in groups (Basic, In, Out, In-Out, Overshoot, User), drawn as mini curves.
//     Click a preset to apply it; hover it to preview the motion in the graph.
//   • Modes: Smart (pairs of selected keys get the whole curve, a lone key gets both sides),
//     In, Out, In-Out. With no keys selected, the keys of the selected layers are used.
//   • Undo/redo of the curve, Mirror, Read (copy the curve of the selected keys), Auto-apply.
//   • Tools: Overshoot and Bounce expressions with slider controls, Remove expressions,
//     Linear spatial interpolation, Continuous (auto-Bezier) temporal, Hold.
//   • Rig: Null Chain adds a null above the selected layer at its anchor, parents the layer to
//     it and selects it, so the next press stacks another null on top (Layer ▸ Null 1 ▸ Null 2).
//
// Keyboard shortcuts: ScriptUI panels take none, so the build also installs this same file as
// three scripts in Scripts\Ease Lab\ (Apply, Mirror, Null Chain), each starting with a line
// `var __easeLabAction = "…";`. They run without the panel: Apply and Mirror use the curve, mode
// and options the panel last saved; the panel shows the mirrored curve and their message when the
// pointer next comes over it (no timer, so an idle panel costs nothing).
// Edit ▸ Keyboard Shortcuts lists them (Ctrl+Alt+Shift+G / M / U by default).
//
// A curve is a cubic Bézier from (0,0) to (1,1) — the same as CSS cubic-bezier(x1, y1, x2, y2).
// It becomes the out ease of a segment's first key and the in ease of its second key:
//   out influence = x1 · 100 %, out speed = y1 / x1 × the segment's average speed
//   in  influence = (1 − x2) · 100 %, in speed = (1 − y2) / (1 − x2) × the average speed
// Average speeds are measured per dimension, along the motion path for spatial properties.
//
// Written from scratch for EffectCraft against After Effects' documented scripting API.
// The segment-speed measuring follows EffectCraft's bundled "Ease Presets" panel
// (MIT OR Apache-2.0). Not affiliated with Kease or its authors.

(function easeLab(thisObj) {
  var TITLE = "Ease Lab";
  var SECTION = "Ease Lab";
  var VERSION = "1.1.0";
  var MIN_INFLUENCE = 0.1;
  var MAX_SPEED = 100;
  var LINEAR = KeyframeInterpolationType.LINEAR;
  var BEZIER = KeyframeInterpolationType.BEZIER;
  var HOLD = KeyframeInterpolationType.HOLD;
  var G = typeof globalThis !== "undefined" ? globalThis : $.global;
  // Set by the keyboard-shortcut scripts: "apply", "mirror" or "nullChain"; empty for the panel.
  var ACTION = typeof G.__easeLabAction === "string" ? G.__easeLabAction : "";

  // ================================================================ curves

  function bz(x1, y1, x2, y2) {
    return { x1: x1, y1: y1, x2: x2, y2: y2 };
  }
  function clamp(v, lo, hi) {
    return Math.min(hi, Math.max(lo, v));
  }
  function finite(v) {
    return typeof v === "number" && isFinite(v);
  }
  function fixCurve(c) {
    if (!c || !finite(c.x1) || !finite(c.y1) || !finite(c.x2) || !finite(c.y2)) return null;
    return bz(clamp(c.x1, 0, 1), clamp(c.y1, -3, 4), clamp(c.x2, 0, 1), clamp(c.y2, -3, 4));
  }
  function copyCurve(c) {
    return bz(c.x1, c.y1, c.x2, c.y2);
  }
  function sameCurve(a, b) {
    var e = 0.0005;
    return Math.abs(a.x1 - b.x1) < e && Math.abs(a.y1 - b.y1) < e && Math.abs(a.x2 - b.x2) < e && Math.abs(a.y2 - b.y2) < e;
  }
  function isLinear(c) {
    return Math.abs(c.y1 - c.x1) < 0.001 && Math.abs(c.y2 - c.x2) < 0.001;
  }
  function mirrored(c) {
    return bz(1 - c.x2, 1 - c.y2, 1 - c.x1, 1 - c.y1);
  }

  // Influence (%) and speed relative to the average, for each side.
  function toEase(c) {
    var x1 = Math.max(c.x1, 0.001), x2 = Math.min(c.x2, 0.999);
    return {
      outInfluence: clamp(x1 * 100, MIN_INFLUENCE, 100),
      outSpeed: clamp(c.y1 / x1, -MAX_SPEED, MAX_SPEED),
      inInfluence: clamp((1 - x2) * 100, MIN_INFLUENCE, 100),
      inSpeed: clamp((1 - c.y2) / (1 - x2), -MAX_SPEED, MAX_SPEED)
    };
  }
  function fromEase(oi, os, ii, is) {
    var a = oi / 100, b = ii / 100;
    return fixCurve(bz(a, os * a, 1 - b, 1 - is * b));
  }

  function pointAt(c, t) {
    var u = 1 - t;
    return [3 * u * u * t * c.x1 + 3 * u * t * t * c.x2 + t * t * t, 3 * u * u * t * c.y1 + 3 * u * t * t * c.y2 + t * t * t];
  }
  // Progress (y) at time x, solving x(t) = x by bisection (x(t) is monotonic for x1, x2 in 0..1).
  function progressAt(c, x) {
    var lo = 0, hi = 1, t = x;
    for (var i = 0; i < 30; i++) {
      t = (lo + hi) / 2;
      if (pointAt(c, t)[0] < x) lo = t;
      else hi = t;
    }
    return pointAt(c, t)[1];
  }
  function fmt(v) {
    var s = String(Math.round(v * 100) / 100);
    return s === "-0" ? "0" : s;
  }
  function curveText(c) {
    return fmt(c.x1) + ", " + fmt(c.y1) + ", " + fmt(c.x2) + ", " + fmt(c.y2);
  }
  function parseCurve(text) {
    var nums = String(text).match(/-?\d*\.?\d+(e-?\d+)?/gi);
    if (!nums || nums.length !== 4) return null;
    return fixCurve(bz(parseFloat(nums[0]), parseFloat(nums[1]), parseFloat(nums[2]), parseFloat(nums[3])));
  }

  // ================================================================ presets

  function P(name, x1, y1, x2, y2) {
    return { name: name, curve: bz(x1, y1, x2, y2) };
  }
  var LIBRARY = [
    { name: "Basic", presets: [
      P("Linear", 0, 0, 1, 1), P("Easy Ease", 0.333, 0, 0.667, 1), P("Ease In", 0.42, 0, 1, 1), P("Ease Out", 0, 0, 0.58, 1),
      P("In-Out", 0.42, 0, 0.58, 1), P("Smooth", 0.45, 0.05, 0.55, 0.95), P("Snap", 0.9, 0, 0.1, 1), P("Swift", 0.55, 0, 0.1, 1)
    ] },
    { name: "In", presets: [
      P("Sine", 0.12, 0, 0.39, 0), P("Quad", 0.11, 0, 0.5, 0), P("Cubic", 0.32, 0, 0.67, 0), P("Quart", 0.5, 0, 0.75, 0),
      P("Quint", 0.64, 0, 0.78, 0), P("Expo", 0.7, 0, 0.84, 0), P("Circ", 0.55, 0, 1, 0.45), P("Back", 0.36, 0, 0.66, -0.56)
    ] },
    { name: "Out", presets: [
      P("Sine", 0.61, 1, 0.88, 1), P("Quad", 0.5, 1, 0.89, 1), P("Cubic", 0.33, 1, 0.68, 1), P("Quart", 0.25, 1, 0.5, 1),
      P("Quint", 0.22, 1, 0.36, 1), P("Expo", 0.16, 1, 0.3, 1), P("Circ", 0.01, 0.55, 0.45, 1), P("Back", 0.34, 1.56, 0.64, 1)
    ] },
    { name: "In-Out", presets: [
      P("Sine", 0.37, 0, 0.63, 1), P("Quad", 0.45, 0, 0.55, 1), P("Cubic", 0.65, 0, 0.35, 1), P("Quart", 0.76, 0, 0.24, 1),
      P("Quint", 0.83, 0, 0.17, 1), P("Expo", 0.87, 0, 0.13, 1), P("Circ", 0.85, 0, 0.15, 1), P("Back", 0.68, -0.6, 0.32, 1.6)
    ] },
    { name: "Overshoot", presets: [
      P("Pop", 0.18, 0.89, 0.32, 1.28), P("Back Out", 0.34, 1.56, 0.64, 1), P("Strong", 0.2, 2, 0.4, 1), P("Settle", 0.3, 1.35, 0.5, 1),
      P("Anticipate", 0.6, -0.28, 0.74, 0.05), P("Wind Up", 0.7, -0.6, 0.85, 0.2), P("Back I-O", 0.68, -0.6, 0.32, 1.6), P("Rubber", 0.5, -0.5, 0.5, 1.5)
    ] }
  ];
  var USER = "User";
  var PAGE = 8;

  // ================================================================ settings

  function readSetting(key, fallback) {
    try {
      if (app.settings.haveSetting(SECTION, key)) return JSON.parse(app.settings.getSetting(SECTION, key));
    } catch (e) {}
    return fallback;
  }
  function writeSetting(key, value) {
    try {
      app.settings.saveSetting(SECTION, key, JSON.stringify(value));
    } catch (e) {}
  }
  function cleanName(name) {
    var n = String(name === undefined || name === null ? "" : name).replace(/^\s+|\s+$/g, "");
    return n.length > 0 && n.length <= 40 ? n : null;
  }
  function loadUser() {
    var doc = readSetting("userPresets", null), out = [];
    var list = doc && doc.presets instanceof Array ? doc.presets : [];
    for (var i = 0; i < list.length; i++) {
      var n = cleanName(list[i] && list[i].name), c = fixCurve(list[i] && list[i].curve);
      if (n && c && findByName(out, n) < 0) out.push({ name: n, curve: c });
    }
    return out;
  }
  function saveUser() {
    writeSetting("userPresets", { version: 1, presets: userPresets });
  }
  function findByName(list, name) {
    for (var i = 0; i < list.length; i++) if (list[i].name.toLowerCase() === name.toLowerCase()) return i;
    return -1;
  }

  var userPresets = loadUser();
  var prefs = readSetting("prefs", {});
  var ACCENTS = {
    Blue: [0.29, 0.56, 1], Green: [0.3, 0.8, 0.5], Orange: [1, 0.6, 0.2], Purple: [0.66, 0.45, 1], Red: [1, 0.36, 0.4]
  };
  var accentName = ACCENTS[prefs.accent] ? prefs.accent : "Blue";
  var ready = false;
  function savePrefs() {
    if (!ready) return;
    writeSetting("prefs", {
      accent: accentName, mode: modeList.selection ? modeList.selection.index : 0, auto: autoBox.value,
      layerKeys: layerKeysBox.value, preview: previewBox.value, group: groupList.selection ? groupList.selection.index : 0,
      curve: working
    });
  }

  // ================================================================ keyframes

  function eligible(p) {
    try {
      return p.propertyType === PropertyType.PROPERTY && p.numKeys >= 2 && p.isInterpolationTypeValid(BEZIER);
    } catch (e) {
      return false;
    }
  }
  function allKeys(p) {
    var out = [];
    for (var k = 1; k <= p.numKeys; k++) out.push(k);
    return out;
  }
  // Every keyed property inside a layer or property group.
  function keyedIn(group, out) {
    var n = 0;
    try { n = group.numProperties; } catch (e) { return; }
    for (var i = 1; i <= n; i++) {
      var p;
      try { p = group.property(i); } catch (e2) { continue; }
      if (!p) continue;
      if (p.propertyType === PropertyType.PROPERTY) {
        if (eligible(p)) out.push(p);
      } else keyedIn(p, out);
    }
  }
  function activeComp() {
    var c = app.project ? app.project.activeItem : null;
    return c instanceof CompItem ? c : null;
  }
  // {prop, keys}: the selected keys of selected properties; with none, every key of the selected
  // layers' keyed properties (when that option is on).
  function targets() {
    var comp = activeComp(), out = [];
    if (!comp) return out;
    var props = comp.selectedProperties;
    for (var i = 0; i < props.length; i++) {
      var p = props[i];
      if (!eligible(p)) continue;
      var keys = p.selectedKeys;
      if (keys.length) out.push({ prop: p, keys: keys.slice().sort(function (a, b) { return a - b; }) });
    }
    if (out.length || !useLayerKeys()) return out;
    var layers = comp.selectedLayers, found = [];
    for (var l = 0; l < layers.length; l++) keyedIn(layers[l], found);
    for (var f = 0; f < found.length; f++) out.push({ prop: found[f], keys: allKeys(found[f]) });
    return out;
  }

  function useLayerKeys() {
    return ACTION ? prefs.layerKeys !== false : layerKeysBox.value;
  }

  function layerOf(p) {
    return p.propertyGroup(p.propertyDepth);
  }
  function pathLength(a, outTangent, inTangent, b) {
    var pts = [], n = Math.max(a.length, b.length), len = 0, prev = null;
    for (var d = 0; d < n; d++) pts.push([a[d] || 0, (a[d] || 0) + (outTangent[d] || 0), (b[d] || 0) + (inTangent[d] || 0), b[d] || 0]);
    for (var s = 0; s <= 96; s++) {
      var t = s / 96, u = 1 - t, pt = [];
      for (var e = 0; e < n; e++) pt.push(u * u * u * pts[e][0] + 3 * u * u * t * pts[e][1] + 3 * u * t * t * pts[e][2] + t * t * t * pts[e][3]);
      if (prev) {
        var sq = 0;
        for (var f = 0; f < n; f++) sq += (pt[f] - prev[f]) * (pt[f] - prev[f]);
        len += Math.sqrt(sq);
      }
      prev = pt;
    }
    return len;
  }
  // Average speed of the segment a → a+1 for each entry of its eases; null without duration.
  function slopes(p, a) {
    var stretch = 100;
    try { stretch = layerOf(p).stretch || 100; } catch (e) {}
    var dur = (p.keyTime(a + 1) - p.keyTime(a)) * 100 / stretch;
    if (!(dur > 0) || !isFinite(dur)) return null;
    var n = Math.max(1, p.keyOutTemporalEase(a).length);
    var v0 = p.keyValue(a), v1 = p.keyValue(a + 1), out = [];
    var vt = p.propertyValueType;
    if (vt === PropertyValueType.TwoD_SPATIAL || vt === PropertyValueType.ThreeD_SPATIAL) {
      var speed = pathLength(v0, p.keyOutSpatialTangent(a), p.keyInSpatialTangent(a + 1), v1) / dur;
      for (var i = 0; i < n; i++) out.push(speed);
    } else if (typeof v0 === "number" && typeof v1 === "number") {
      out.push((v1 - v0) / dur);
    } else if (v0 instanceof Array && v1 instanceof Array && v0.length === v1.length) {
      for (var d = 0; d < n; d++) out.push(((v1[d] || 0) - (v0[d] || 0)) / dur);
    } else {
      for (var j = 0; j < n; j++) out.push(1 / dur);
    }
    return out;
  }
  function easesFor(s, speed, influence) {
    var out = [];
    for (var d = 0; d < s.length; d++) out.push(new KeyframeEase(speed * s[d], influence));
    return out;
  }
  function easeSide(p, k, isOut, eases, interp) {
    var inType = p.keyInInterpolationType(k), outType = p.keyOutInterpolationType(k);
    var inEase = p.keyInTemporalEase(k), outEase = p.keyOutTemporalEase(k);
    if (p.keyTemporalContinuous(k)) p.setTemporalContinuousAtKey(k, false);
    if (p.keyTemporalAutoBezier(k)) p.setTemporalAutoBezierAtKey(k, false);
    if (isOut) {
      p.setTemporalEaseAtKey(k, inEase, eases);
      p.setInterpolationTypeAtKey(k, inType, interp);
    } else {
      p.setTemporalEaseAtKey(k, eases, outEase);
      p.setInterpolationTypeAtKey(k, interp, outType);
    }
  }
  function contains(list, v) {
    for (var i = 0; i < list.length; i++) if (list[i] === v) return true;
    return false;
  }
  // Which sides of key k to ease: {inSide, outSide}.
  function sidesOf(mode, keys, k) {
    if (mode === "In") return { inSide: true, outSide: false };
    if (mode === "Out") return { inSide: false, outSide: true };
    if (mode === "In-Out") return { inSide: true, outSide: true };
    var prev = contains(keys, k - 1), next = contains(keys, k + 1);
    if (!prev && !next) return { inSide: true, outSide: true };
    return { inSide: prev, outSide: next };
  }

  // Apply curve c to the targets, in one undo step. Returns {keys, roving, props}.
  function applyCurve(c, mode, label) {
    var list = targets(), sides = [], keys = 0, roving = 0;
    var e = toEase(c), interp = isLinear(c) ? LINEAR : BEZIER;
    for (var i = 0; i < list.length; i++) {
      var p = list[i].prop, ks = list[i].keys;
      for (var j = 0; j < ks.length; j++) {
        var k = ks[j], before = sides.length, side = sidesOf(mode, ks, k);
        if (p.keyRoving(k)) {
          roving++;
          continue;
        }
        var s = side.inSide && k > 1 ? slopes(p, k - 1) : null;
        if (s && p.keyOutInterpolationType(k - 1) !== HOLD) sides.push({ p: p, k: k, out: false, eases: easesFor(s, e.inSpeed, e.inInfluence) });
        s = side.outSide && k < p.numKeys ? slopes(p, k) : null;
        if (s) sides.push({ p: p, k: k, out: true, eases: easesFor(s, e.outSpeed, e.outInfluence) });
        if (sides.length > before) keys++;
      }
    }
    if (!sides.length) return { keys: 0, roving: roving, props: list.length };
    app.beginUndoGroup(label || "Ease Lab");
    try {
      for (var x = 0; x < sides.length; x++) easeSide(sides[x].p, sides[x].k, sides[x].out, sides[x].eases, interp);
    } finally {
      app.endUndoGroup();
    }
    return { keys: keys, roving: roving, props: list.length };
  }

  // The curve between the first two neighbouring selected keys (or a key and the next one).
  function readCurve() {
    var list = targets();
    for (var i = 0; i < list.length; i++) {
      var p = list[i].prop, ks = list[i].keys, a = -1;
      for (var j = 0; j < ks.length && a < 0; j++) if (contains(ks, ks[j] + 1)) a = ks[j];
      if (a < 0 && ks.length && ks[0] < p.numKeys) a = ks[0];
      if (a < 0 || p.keyOutInterpolationType(a) === HOLD) continue;
      var s = slopes(p, a);
      if (!s) continue;
      var d = 0;
      for (var q = 1; q < s.length; q++) if (Math.abs(s[q]) > Math.abs(s[d])) d = q;
      if (Math.abs(s[d]) < 1e-12) continue;
      if (p.keyOutInterpolationType(a) === LINEAR && p.keyInInterpolationType(a + 1) === LINEAR) return bz(0, 0, 1, 1);
      var o = p.keyOutTemporalEase(a), n = p.keyInTemporalEase(a + 1);
      var oe = o[d] || o[0], ne = n[d] || n[0];
      if (oe && ne) return fromEase(oe.influence, oe.speed / s[d], ne.influence, ne.speed / s[d]);
    }
    return null;
  }

  // ================================================================ tools

  // Selected properties with keys; with none, the keyed properties of the selected layers.
  function toolProps(needKeys) {
    var comp = activeComp(), out = [];
    if (!comp) return out;
    var props = comp.selectedProperties;
    for (var i = 0; i < props.length; i++) {
      var p = props[i];
      if (p.propertyType !== PropertyType.PROPERTY) continue;
      if (needKeys && p.numKeys < 1) continue;
      out.push(p);
    }
    if (out.length) return out;
    var layers = comp.selectedLayers;
    for (var l = 0; l < layers.length; l++) keyedIn(layers[l], out);
    return out;
  }
  function keysToUse(p) {
    var s = p.selectedKeys;
    return s && s.length ? s : allKeys(p);
  }

  // A slider named `name` on the layer (added with `value` when missing); null if it can't be.
  function slider(layer, name, value) {
    try {
      var fx = layer.property("ADBE Effect Parade");
      if (fx.property(name)) return fx.property(name);
      var s = fx.addProperty("ADBE Slider Control");
      s.name = name;
      s.property(1).setValue(value);
      return s;
    } catch (e) {
      return null;
    }
  }

  var OVERSHOOT = [
    "// Ease Lab: Overshoot (edit the sliders \"EL Overshoot …\")",
    "var amp = 0.05, freq = 2.5, decay = 6;",
    "try { amp = effect(\"EL Overshoot Amplitude\")(\"Slider\") / 100; freq = effect(\"EL Overshoot Frequency\")(\"Slider\"); decay = effect(\"EL Overshoot Decay\")(\"Slider\"); } catch (err) {}",
    "var n = 0;",
    "if (numKeys > 0) { n = nearestKey(time).index; if (key(n).time > time) n--; }",
    "var res = value;",
    "if (n > 0) {",
    "  var t = time - key(n).time;",
    "  var v = velocityAtTime(key(n).time - thisComp.frameDuration / 10);",
    "  res = value + v * amp * Math.sin(freq * t * 2 * Math.PI) / Math.exp(decay * t);",
    "}",
    "res;"
  ].join("\n");

  var BOUNCE = [
    "// Ease Lab: Bounce (edit the sliders \"EL Bounce …\")",
    "var e = 0.6, g = 5000, nMax = 6;",
    "try { e = effect(\"EL Bounce Elasticity\")(\"Slider\") / 100; g = effect(\"EL Bounce Gravity\")(\"Slider\"); nMax = effect(\"EL Bounce Count\")(\"Slider\"); } catch (err) {}",
    "var n = 0;",
    "if (numKeys > 0) { n = nearestKey(time).index; if (key(n).time > time) n--; }",
    "var res = value;",
    "if (n > 0 && g > 0) {",
    "  var t = time - key(n).time;",
    "  var v = velocityAtTime(key(n).time - 0.001) * -e;",
    "  var isArr = v instanceof Array;",
    "  var vl = isArr ? length(v) : Math.abs(v);",
    "  var vu = isArr ? (vl > 0 ? normalize(v) : v * 0) : (v < 0 ? -1 : 1);",
    "  var tCur = 0, segDur = 2 * vl / g, tNext = segDur, nb = 1;",
    "  while (tNext < t && nb <= nMax && segDur > 0.0001) { vl *= e; segDur *= e; tCur = tNext; tNext += segDur; nb++; }",
    "  if (nb <= nMax && vl > 0) { var dt = t - tCur; res = value + vu * (dt * (vl - g * dt / 2)); }",
    "}",
    "res;"
  ].join("\n");

  function addExpression(kind) {
    var props = toolProps(true), done = 0, layersDone = [];
    if (!props.length) return "Select keyed properties (or layers) first";
    app.beginUndoGroup("Ease Lab: " + kind);
    try {
      for (var i = 0; i < props.length; i++) {
        var p = props[i];
        if (!p.canSetExpression) continue;
        var layer = layerOf(p);
        if (!contains(layersDone, layer.index)) {
          layersDone.push(layer.index);
          if (kind === "Overshoot") {
            slider(layer, "EL Overshoot Amplitude", 5);
            slider(layer, "EL Overshoot Frequency", 2.5);
            slider(layer, "EL Overshoot Decay", 6);
          } else {
            slider(layer, "EL Bounce Elasticity", 60);
            slider(layer, "EL Bounce Gravity", 5000);
            slider(layer, "EL Bounce Count", 6);
          }
        }
        p.expression = kind === "Overshoot" ? OVERSHOOT : BOUNCE;
        p.expressionEnabled = true;
        done++;
      }
    } finally {
      app.endUndoGroup();
    }
    var tip = kind === "Overshoot" ? " (it shows where a key is reached at speed: ease Out, not In)" : "";
    return done ? kind + " added to " + done + " propert" + (done === 1 ? "y" : "ies") + tip : "No property here takes an expression";
  }

  function removeExpressions() {
    var props = toolProps(false), done = 0;
    app.beginUndoGroup("Ease Lab: Remove Expressions");
    try {
      for (var i = 0; i < props.length; i++) {
        var p = props[i];
        if (p.expression && /Ease Lab:/.test(p.expression)) {
          p.expression = "";
          done++;
        }
      }
    } finally {
      app.endUndoGroup();
    }
    return done ? "Removed " + done + " Ease Lab expression(s); the EL sliders stay" : "No Ease Lab expressions on the selection";
  }

  function forKeys(label, needSpatial, fn) {
    var props = toolProps(true), done = 0;
    app.beginUndoGroup("Ease Lab: " + label);
    try {
      for (var i = 0; i < props.length; i++) {
        var p = props[i];
        if (p.numKeys < 1) continue;
        if (needSpatial && !p.isSpatial) continue;
        var ks = keysToUse(p);
        for (var j = 0; j < ks.length; j++) {
          if (fn(p, ks[j]) !== false) done++;
        }
      }
    } finally {
      app.endUndoGroup();
    }
    return done;
  }

  function linearSpatial() {
    var n = forKeys("Linear Spatial", true, function (p, k) {
      var v = p.keyValue(k), zero = [];
      for (var d = 0; d < (v.length || 2); d++) zero.push(0);
      try { p.setSpatialContinuousAtKey(k, false); } catch (e) {}
      try { p.setSpatialAutoBezierAtKey(k, false); } catch (e2) {}
      p.setSpatialTangentsAtKey(k, zero, zero);
    });
    return n ? "Straight motion path at " + n + " key(s)" : "Select keys of Position (or another spatial property)";
  }
  function continuousTemporal() {
    var n = forKeys("Continuous", false, function (p, k) {
      if (!p.isInterpolationTypeValid(BEZIER)) return false;
      p.setInterpolationTypeAtKey(k, BEZIER, BEZIER);
      p.setTemporalContinuousAtKey(k, true);
      p.setTemporalAutoBezierAtKey(k, true);
    });
    return n ? "Continuous auto-Bezier at " + n + " key(s)" : "Select keyframes first";
  }
  function holdKeys() {
    var n = forKeys("Hold", false, function (p, k) {
      if (!p.isInterpolationTypeValid(HOLD)) return false;
      p.setInterpolationTypeAtKey(k, p.keyInInterpolationType(k), HOLD);
    });
    return n ? "Hold after " + n + " key(s)" : "Select keyframes first";
  }

  // ---------------------------------------------------------------- rig

  // "Logo" → "Logo Null 1", "Logo Null 1" → "Logo Null 2": the next number not used in the comp.
  function nextNullName(comp, name) {
    var m = /^(.*) Null (\d+)$/.exec(name), base = m ? m[1] : name, k = m ? parseInt(m[2], 10) + 1 : 1;
    var used = {};
    for (var i = 1; i <= comp.numLayers; i++) used[comp.layer(i).name] = true;
    while (used[base + " Null " + k]) k++;
    return base + " Null " + k;
  }
  // A null above the selected layer, at its anchor (its position), in its place in the parent
  // chain: the layer's old parent becomes the null's, the null the layer's (the layer stays
  // where it is). The null is selected so the next run stacks another one above it. With several
  // layers selected, one null parents them all, at the first one.
  function nullChain() {
    var comp = activeComp();
    if (!comp) return "Open a composition first";
    var layers = comp.selectedLayers;
    if (!layers.length) return "Select a layer first";
    // Layers whose parent is also selected keep it, so a selected chain stays a chain.
    var picked = [], ids = [];
    for (var a = 0; a < layers.length; a++) ids.push(layers[a].index);
    for (var b = 0; b < layers.length; b++) {
      var lp = layers[b].parent;
      if (!lp || !contains(ids, lp.index)) picked.push(layers[b]);
    }
    var first = picked[0];
    // The null takes the old parent when the layers share it; none otherwise.
    var old = first.parent;
    for (var i = 1; i < picked.length; i++) {
      var pi = picked[i].parent;
      if ((pi ? pi.index : 0) !== (old ? old.index : 0)) old = null;
    }
    var n;
    app.beginUndoGroup("Ease Lab: Null Chain");
    try {
      n = comp.layers.addNull();
      n.name = nextNullName(comp, first.name);
      try { n.moveBefore(first); } catch (e0) {}
      try {
        n.inPoint = first.inPoint;
        n.outPoint = first.outPoint;
      } catch (e1) {}
      try { if (first.threeDLayer) n.threeDLayer = true; } catch (e2) {}
      // In the old parent's space the null sits where the layer's anchor is: its position.
      n.setParentWithJump(old);
      var pos = first.transform.position.value, np = n.transform.position, v = np.value;
      if (pos && pos.length && v && v.length) {
        for (var d = 0; d < v.length && d < pos.length; d++) v[d] = pos[d];
        np.setValue(v);
      }
      for (var j = 0; j < picked.length; j++) picked[j].parent = n;
      for (var k = 0; k < layers.length; k++) layers[k].selected = false;
      n.selected = true;
    } finally {
      app.endUndoGroup();
    }
    var what = picked.length > 1 ? picked.length + " layers" : "“" + first.name + "”";
    return "Added “" + n.name + "” as the parent of " + what;
  }

  // ================================================================ shortcuts (no panel)

  function modeAt(i) {
    return ["Smart", "In", "Out", "In-Out"][i >= 0 && i < 4 ? i : 0];
  }
  // The panel shows this the next time it looks (or when it opens).
  function report(text) {
    writeSetting("status", { text: text, at: new Date().getTime() });
    return text;
  }
  function applyResult(r, what, mode) {
    var skipped = r.roving ? "; skipped " + r.roving + " roving key(s)" : "";
    if (r.keys) return "Eased " + r.keys + " key(s) with " + what + " (" + mode + ")" + skipped;
    if (!activeComp()) return "Open a composition first";
    return skipped ? "Nothing eased" + skipped : "Select keyframes (or a layer with keys)";
  }
  function runAction(action) {
    var curve = fixCurve(prefs.curve) || bz(0.333, 0, 0.667, 1), mode = modeAt(prefs.mode);
    if (action === "apply") return report(applyResult(applyCurve(curve, mode, "Ease Lab: Apply"), "the curve", mode));
    if (action === "mirror") {
      prefs.curve = mirrored(curve);
      writeSetting("prefs", prefs);
      if (!prefs.auto) return report("Mirrored: " + curveText(prefs.curve));
      return report(applyResult(applyCurve(prefs.curve, mode, "Ease Lab: Apply"), "the mirrored curve", mode));
    }
    if (action === "nullChain") return report(nullChain());
    return "Unknown Ease Lab action “" + action + "”";
  }
  if (ACTION) {
    try {
      runAction(ACTION);
    } catch (e) {
      report("Error: " + (e && e.message ? e.message : e));
    }
    return;
  }

  // ================================================================ panel

  var ui = thisObj instanceof Panel ? thisObj : new Window("palette", TITLE, undefined, { resizeable: true });
  ui.orientation = "column";
  ui.alignChildren = ["fill", "top"];
  ui.spacing = 6;
  ui.margins = 8;

  var BG = [0.105, 0.11, 0.125, 1];
  var BG2 = [0.15, 0.155, 0.175, 1];
  var GRID = [1, 1, 1, 0.07];
  var GUIDE = [1, 1, 1, 0.22];
  var TEXT = [0.85, 0.86, 0.9, 1];
  var DIM = [0.55, 0.57, 0.63, 1];
  function accent(a) {
    var c = ACCENTS[accentName];
    return [c[0], c[1], c[2], a === undefined ? 1 : a];
  }

  var working = fixCurve(prefs.curve) || bz(0.333, 0, 0.667, 1);
  var history = [copyCurve(working)], future = [];
  var hoverPreset = null, previewStart = 0, previewTask = null;
  var selectedTile = -1;

  var tabs = ui.add("tabbedpanel");
  tabs.alignChildren = ["fill", "top"];
  var easeTab = tabs.add("tab", undefined, "Ease");
  var toolTab = tabs.add("tab", undefined, "Tools");
  var rigTab = tabs.add("tab", undefined, "Rig");
  easeTab.orientation = toolTab.orientation = rigTab.orientation = "column";
  easeTab.alignChildren = toolTab.alignChildren = rigTab.alignChildren = ["fill", "top"];
  easeTab.spacing = toolTab.spacing = rigTab.spacing = 6;
  easeTab.margins = toolTab.margins = rigTab.margins = 6;

  // ---------------------------------------------------------------- graph editor

  var graph = easeTab.add("group", undefined, { name: "graph" });
  graph.alignment = ["fill", "top"];
  graph.preferredSize = [250, 170];
  graph.minimumSize = [180, 130];
  var drag = 0; // 0 none, 1 out handle, 2 in handle
  var view = { lo: -0.5, hi: 1.5 };

  function updateView() {
    var lo = -0.5, hi = 1.5;
    lo = Math.min(lo, working.y1 - 0.1, working.y2 - 0.1);
    hi = Math.max(hi, working.y1 + 0.1, working.y2 + 0.1);
    view.lo = lo;
    view.hi = hi;
  }
  function geom() {
    var w = graph.size ? graph.size.width : 250, h = graph.size ? graph.size.height : 170;
    var mx = 14, my = 14;
    return { w: w, h: h, mx: mx, my: my, iw: Math.max(10, w - 2 * mx), ih: Math.max(10, h - 2 * my - 14) };
  }
  function toScreen(gm, x, y) {
    return [gm.mx + gm.iw * x, gm.my + gm.ih * (1 - (y - view.lo) / (view.hi - view.lo))];
  }
  function fromScreen(gm, sx, sy) {
    return [(sx - gm.mx) / gm.iw, view.lo + (1 - (sy - gm.my) / gm.ih) * (view.hi - view.lo)];
  }
  function line(g, pen, a, b) {
    g.newPath();
    g.moveTo(a[0], a[1]);
    g.lineTo(b[0], b[1]);
    g.strokePath(pen);
  }
  function dot(g, brush, p, r) {
    g.newPath();
    g.ellipsePath(p[0] - r, p[1] - r, 2 * r, 2 * r);
    g.fillPath(brush);
  }
  function curvePath(g, gm, c, pen) {
    g.newPath();
    for (var s = 0; s <= 64; s++) {
      var q = pointAt(c, s / 64), sp = toScreen(gm, q[0], q[1]);
      if (s === 0) g.moveTo(sp[0], sp[1]);
      else g.lineTo(sp[0], sp[1]);
    }
    g.strokePath(pen);
  }

  graph.onDraw = function () {
    var g = this.graphics, gm = geom();
    g.newPath();
    g.rectPath(0, 0, gm.w, gm.h);
    g.fillPath(g.newBrush(g.BrushType.SOLID_COLOR, BG));
    var gridPen = g.newPen(g.PenType.SOLID_COLOR, GRID, 1);
    for (var i = 1; i < 4; i++) line(g, gridPen, toScreen(gm, i / 4, view.lo), toScreen(gm, i / 4, view.hi));
    var guide = g.newPen(g.PenType.SOLID_COLOR, GUIDE, 1);
    line(g, guide, toScreen(gm, 0, 0), toScreen(gm, 1, 0));
    line(g, guide, toScreen(gm, 0, 1), toScreen(gm, 1, 1));
    line(g, gridPen, toScreen(gm, 0, view.lo), toScreen(gm, 0, view.hi));
    line(g, gridPen, toScreen(gm, 1, view.lo), toScreen(gm, 1, view.hi));

    if (hoverPreset && !sameCurve(hoverPreset.curve, working)) curvePath(g, gm, hoverPreset.curve, g.newPen(g.PenType.SOLID_COLOR, [1, 1, 1, 0.35], 1.5));

    var k0 = toScreen(gm, 0, 0), k1 = toScreen(gm, 1, 1);
    var h1 = toScreen(gm, working.x1, working.y1), h2 = toScreen(gm, working.x2, working.y2);
    var handlePen = g.newPen(g.PenType.SOLID_COLOR, [1, 1, 1, 0.55], 1);
    line(g, handlePen, k0, h1);
    line(g, handlePen, k1, h2);
    curvePath(g, gm, working, g.newPen(g.PenType.SOLID_COLOR, accent(), 2.5));

    var white = g.newBrush(g.BrushType.SOLID_COLOR, [0.95, 0.95, 0.97, 1]);
    dot(g, white, k0, 3.5);
    dot(g, white, k1, 3.5);
    dot(g, g.newBrush(g.BrushType.SOLID_COLOR, accent(0.35)), drag === 1 ? h1 : drag === 2 ? h2 : [-99, -99], 10);
    dot(g, g.newBrush(g.BrushType.SOLID_COLOR, accent()), h1, 5.5);
    dot(g, g.newBrush(g.BrushType.SOLID_COLOR, accent()), h2, 5.5);
    dot(g, g.newBrush(g.BrushType.SOLID_COLOR, BG), h1, 2.5);
    dot(g, g.newBrush(g.BrushType.SOLID_COLOR, BG), h2, 2.5);

    // Motion preview: a dot travelling with the hovered (or working) curve.
    var pc = hoverPreset ? hoverPreset.curve : working;
    if (previewTask !== null) {
      var cycle = 1400, ph = ((Date.now() - previewStart) % (cycle + 500)) / cycle;
      var pr = progressAt(pc, Math.min(1, ph));
      var ty = gm.h - 9, tx0 = gm.mx, tx1 = gm.mx + gm.iw;
      line(g, g.newPen(g.PenType.SOLID_COLOR, [1, 1, 1, 0.12], 2), [tx0, ty], [tx1, ty]);
      dot(g, g.newBrush(g.BrushType.SOLID_COLOR, accent()), [tx0 + (tx1 - tx0) * clamp(pr, -0.3, 1.3), ty], 4.5);
    } else {
      var e = toEase(working);
      var info = "out " + Math.round(e.outInfluence) + "%  ·  in " + Math.round(e.inInfluence) + "%";
      g.drawString(info, g.newPen(g.PenType.SOLID_COLOR, DIM, 1), gm.mx, gm.h - 15, ScriptUI.newFont("dialog", "REGULAR", 10));
    }
  };

  function pick(gm, x, y) {
    var h1 = toScreen(gm, working.x1, working.y1), h2 = toScreen(gm, working.x2, working.y2);
    var d1 = (h1[0] - x) * (h1[0] - x) + (h1[1] - y) * (h1[1] - y);
    var d2 = (h2[0] - x) * (h2[0] - x) + (h2[1] - y) * (h2[1] - y);
    return d1 <= d2 ? 1 : 2;
  }
  function moveHandle(ev) {
    var gm = geom(), v = fromScreen(gm, ev.clientX, ev.clientY);
    var x = clamp(v[0], 0, 1), y = clamp(v[1], view.lo, view.hi);
    if (drag === 1) {
      working.x1 = x;
      working.y1 = ev.shiftKey ? 0 : y;
    } else if (drag === 2) {
      working.x2 = x;
      working.y2 = ev.shiftKey ? 1 : y;
    }
    curveField.text = curveText(working);
  }
  var sawButtons = false;
  graph.addEventListener("mousedown", function (ev) {
    if (ev.button !== undefined && ev.button !== 0) return;
    drag = pick(geom(), ev.clientX, ev.clientY);
    sawButtons = false;
    selectedTile = -1;
    moveHandle(ev);
  });
  graph.addEventListener("mousemove", function (ev) {
    if (!drag) return;
    // A move with no button held after moves with one: the release was missed.
    if (ev.buttons > 0) sawButtons = true;
    else if (sawButtons) return endDrag();
    moveHandle(ev);
  });
  graph.addEventListener("mouseup", function () {
    endDrag();
  });
  function endDrag() {
    if (!drag) return;
    drag = 0;
    commit(working, true);
    if (autoBox.value) doApply("the curve");
    else status("Curve " + curveText(working) + " — click Apply");
  }

  // ---------------------------------------------------------------- curve history

  function commit(c, keepWorking) {
    var next = copyCurve(c);
    if (!keepWorking) working = copyCurve(c);
    var last = history[history.length - 1];
    if (!last || !sameCurve(last, next)) {
      history.push(next);
      if (history.length > 60) history.shift();
      future = [];
    }
    updateView();
    curveField.text = curveText(working);
    savePrefs();
  }
  function undoCurve() {
    if (history.length < 2) return status("Nothing to undo");
    future.push(history.pop());
    working = copyCurve(history[history.length - 1]);
    updateView();
    curveField.text = curveText(working);
    status("Curve undone");
  }
  function redoCurve() {
    if (!future.length) return status("Nothing to redo");
    var c = future.pop();
    history.push(c);
    working = copyCurve(c);
    updateView();
    curveField.text = curveText(working);
    status("Curve redone");
  }

  // ---------------------------------------------------------------- controls

  var row1 = easeTab.add("group");
  row1.alignChildren = ["fill", "center"];
  row1.spacing = 4;
  var undoBtn = row1.add("button", undefined, "Undo", { name: "undoCurve" });
  var redoBtn = row1.add("button", undefined, "Redo", { name: "redoCurve" });
  var mirrorBtn = row1.add("button", undefined, "Mirror", { name: "mirror" });
  var readBtn = row1.add("button", undefined, "Read", { name: "read" });
  undoBtn.helpTip = "Previous curve";
  redoBtn.helpTip = "Next curve";
  mirrorBtn.helpTip = "Swap the in and out sides of the curve (Ctrl+Alt+Shift+M)";
  readBtn.helpTip = "Copy the curve between the selected keyframes";

  var row2 = easeTab.add("group");
  row2.alignChildren = ["left", "center"];
  row2.spacing = 6;
  var modeList = row2.add("dropdownlist", undefined, ["Smart", "In", "Out", "In-Out"], { name: "mode" });
  modeList.helpTip = "Smart: neighbouring selected keys get the whole curve, a lone key both sides";
  var autoBox = row2.add("checkbox", undefined, "Auto", { name: "auto" });
  autoBox.helpTip = "Apply the curve when you let go of a handle";
  var applyBtn = row2.add("button", undefined, "Apply", { name: "apply" });
  applyBtn.helpTip = "Apply the curve to the selected keyframes (Ctrl+Alt+Shift+G)";
  applyBtn.alignment = ["fill", "center"];

  var row3 = easeTab.add("group");
  row3.alignChildren = ["left", "center"];
  row3.spacing = 4;
  var bezLabel = row3.add("statictext", undefined, "Bézier");
  bezLabel.helpTip = "cubic-bezier(x1, y1, x2, y2) — paste one from the web too";
  var curveField = row3.add("edittext", undefined, curveText(working), { name: "curve" });
  curveField.alignment = ["fill", "center"];
  curveField.characters = 18;

  // ---------------------------------------------------------------- presets

  var libHead = easeTab.add("group");
  libHead.alignChildren = ["left", "center"];
  libHead.spacing = 4;
  var groupNames = [];
  for (var gi = 0; gi < LIBRARY.length; gi++) groupNames.push(LIBRARY[gi].name);
  groupNames.push(USER);
  var groupList = libHead.add("dropdownlist", undefined, groupNames, { name: "group" });
  groupList.alignment = ["fill", "center"];
  var prevPage = libHead.add("button", undefined, "<", { name: "prevPage" });
  var nextPage = libHead.add("button", undefined, ">", { name: "nextPage" });
  prevPage.preferredSize = nextPage.preferredSize = [26, 22];
  var page = 0;

  var tilesBox = easeTab.add("group");
  tilesBox.orientation = "column";
  tilesBox.alignChildren = ["fill", "top"];
  tilesBox.spacing = 4;
  var tiles = [];
  for (var r = 0; r < 2; r++) {
    var tileRow = tilesBox.add("group");
    tileRow.alignChildren = ["fill", "fill"];
    tileRow.spacing = 4;
    for (var col = 0; col < 4; col++) tiles.push(makeTile(tileRow, tiles.length));
  }

  function currentPresets() {
    var i = groupList.selection ? groupList.selection.index : 0;
    return i < LIBRARY.length ? LIBRARY[i].presets : userPresets;
  }
  function isUserGroup() {
    return groupList.selection && groupList.selection.text === USER;
  }
  function presetAt(i) {
    var list = currentPresets();
    return list[page * PAGE + i] || null;
  }

  function makeTile(parent, index) {
    var t = parent.add("group", undefined, { name: "preset" + (index + 1) });
    t.preferredSize = [58, 50];
    t.alignment = ["fill", "fill"];
    t.hover = false;
    t.onDraw = function () {
      var g = this.graphics, w = this.size.width, h = this.size.height, p = presetAt(index);
      g.newPath();
      g.rectPath(0, 0, w, h);
      g.fillPath(g.newBrush(g.BrushType.SOLID_COLOR, p && this.hover ? [0.2, 0.21, 0.24, 1] : BG2));
      if (!p) return;
      if (selectedTile === index) {
        g.newPath();
        g.rectPath(0.5, 0.5, w - 1, h - 1);
        g.strokePath(g.newPen(g.PenType.SOLID_COLOR, accent(), 1.5));
      }
      var c = p.curve, lo = Math.min(-0.15, c.y1, c.y2), hi = Math.max(1.15, c.y1, c.y2);
      var top = 5, bottom = h - 17, left = 7, right = w - 7;
      var at = function (x, y) { return [left + (right - left) * x, bottom - (bottom - top) * (y - lo) / (hi - lo)]; };
      var faint = g.newPen(g.PenType.SOLID_COLOR, GRID, 1);
      line(g, faint, at(0, 0), at(1, 0));
      line(g, faint, at(0, 1), at(1, 1));
      g.newPath();
      for (var s = 0; s <= 28; s++) {
        var q = pointAt(c, s / 28), sp = at(q[0], q[1]);
        if (s === 0) g.moveTo(sp[0], sp[1]);
        else g.lineTo(sp[0], sp[1]);
      }
      g.strokePath(g.newPen(g.PenType.SOLID_COLOR, this.hover || selectedTile === index ? accent() : TEXT, 1.6));
      var font = ScriptUI.newFont("dialog", "REGULAR", 9.5);
      var tw = g.measureString(p.name, font)[0] || p.name.length * 5.5;
      g.drawString(p.name, g.newPen(g.PenType.SOLID_COLOR, this.hover ? TEXT : DIM, 1), Math.max(2, (w - tw) / 2), h - 14, font);
    };
    t.addEventListener("mouseover", function () {
      try { syncFromShortcuts(); } catch (e) {}
      var p = presetAt(index);
      t.hover = true;
      hoverPreset = p;
      if (p && previewBox.value) startPreview();
    });
    t.addEventListener("mouseout", function () {
      t.hover = false;
      if (hoverPreset === presetAt(index)) hoverPreset = null;
      if (!hoverPreset) stopPreview();
    });
    t.addEventListener("click", function () {
      var p = presetAt(index);
      if (!p) return;
      selectedTile = index;
      commit(p.curve, false);
      if (isUserGroup()) nameField.text = p.name;
      doApply("“" + p.name + "”");
    });
    return t;
  }

  function refreshLibrary() {
    var list = currentPresets(), pages = Math.max(1, Math.ceil(list.length / PAGE));
    if (page >= pages) page = pages - 1;
    prevPage.enabled = page > 0;
    nextPage.enabled = page < pages - 1;
    selectedTile = -1;
    for (var i = 0; i < tiles.length; i++) {
      var p = presetAt(i);
      tiles[i].helpTip = p ? p.name + "  (" + curveText(p.curve) + ")" : "";
    }
    var user = isUserGroup();
    saveBtn.enabled = true;
    deleteBtn.enabled = user && userPresets.length > 0;
    if (user && !userPresets.length) status("No presets of your own yet: shape a curve, name it, Save");
  }

  var saveRow = easeTab.add("group");
  saveRow.alignChildren = ["fill", "center"];
  saveRow.spacing = 4;
  var nameField = saveRow.add("edittext", undefined, "", { name: "presetName" });
  nameField.characters = 12;
  nameField.helpTip = "Name for the curve";
  var saveBtn = saveRow.add("button", undefined, "Save", { name: "save" });
  var deleteBtn = saveRow.add("button", undefined, "Delete", { name: "delete" });

  // ---------------------------------------------------------------- tools tab

  function toolButton(parent, text, name, tip, fn) {
    var b = parent.add("button", undefined, text, { name: name });
    b.alignment = ["fill", "top"];
    b.helpTip = tip;
    b.onClick = function () {
      try {
        status(fn());
      } catch (e) {
        status("Error: " + (e && e.message ? e.message : e));
      }
    };
    return b;
  }
  var exprPanel = toolTab.add("panel", undefined, "Expressions");
  exprPanel.alignChildren = ["fill", "top"];
  exprPanel.margins = [8, 14, 8, 8];
  toolButton(exprPanel, "Overshoot", "overshoot", "Springy settle after each key reached at speed (adds EL Overshoot sliders)", function () { return addExpression("Overshoot"); });
  toolButton(exprPanel, "Bounce", "bounce", "Bounces back off each key reached at speed (adds EL Bounce sliders)", function () { return addExpression("Bounce"); });
  toolButton(exprPanel, "Remove", "removeExpr", "Remove Ease Lab expressions from the selection", removeExpressions);

  var interpPanel = toolTab.add("panel", undefined, "Interpolation");
  interpPanel.alignChildren = ["fill", "top"];
  interpPanel.margins = [8, 14, 8, 8];
  toolButton(interpPanel, "Linear Spatial", "linearSpatial", "Straight motion path through the selected Position keys", linearSpatial);
  toolButton(interpPanel, "Continuous", "continuous", "Continuous auto-Bezier speed through the selected keys", continuousTemporal);
  toolButton(interpPanel, "Hold", "hold", "Hold the value after the selected keys", holdKeys);

  var setPanel = toolTab.add("panel", undefined, "Settings");
  setPanel.alignChildren = ["fill", "top"];
  setPanel.margins = [8, 14, 8, 8];
  var layerKeysBox = setPanel.add("checkbox", undefined, "No keys selected: use the layer's keys", { name: "layerKeys" });
  var previewBox = setPanel.add("checkbox", undefined, "Preview motion when hovering a preset", { name: "preview" });
  var accentRow = setPanel.add("group");
  accentRow.add("statictext", undefined, "Accent");
  var accentNames = ["Blue", "Green", "Orange", "Purple", "Red"];
  var accentList = accentRow.add("dropdownlist", undefined, accentNames, { name: "accent" });
  var about = toolTab.add("statictext", undefined, TITLE + " " + VERSION + " · for EffectCraft");
  about.alignment = ["fill", "top"];

  // ---------------------------------------------------------------- rig tab

  var parentPanel = rigTab.add("panel", undefined, "Parenting");
  parentPanel.alignChildren = ["fill", "top"];
  parentPanel.margins = [8, 14, 8, 8];
  toolButton(parentPanel, "Null Chain", "nullChain",
    "Add a null above the selected layer as its parent, and select it: press again to stack another (Ctrl+Alt+Shift+U)", nullChain);
  var rigHelp = rigTab.add("statictext", undefined, "Layer ▸ Null 1 ▸ Null 2 …  each press adds the next parent", { multiline: true });
  rigHelp.alignment = ["fill", "top"];
  var keysHelp = rigTab.add("statictext", undefined, "Shortcuts: Apply Ctrl+Alt+Shift+G · Mirror M · Null Chain U  (Edit ▸ Keyboard Shortcuts ▸ File ▸ Scripts)", { multiline: true });
  keysHelp.alignment = ["fill", "top"];

  // ---------------------------------------------------------------- status

  var statusText = ui.add("statictext", undefined, "", { name: "status" });
  statusText.alignment = ["fill", "bottom"];
  function status(s) {
    statusText.text = s || "";
  }

  // ---------------------------------------------------------------- actions

  function modeName() {
    return modeList.selection ? modeList.selection.text : "Smart";
  }
  function doApply(what) {
    var r;
    try {
      r = applyCurve(working, modeName(), "Ease Lab: Apply");
    } catch (e) {
      status("Error: " + (e && e.message ? e.message : e));
      return;
    }
    var skipped = r.roving ? "; skipped " + r.roving + " roving key(s)" : "";
    if (r.keys) status("Eased " + r.keys + " key(s) with " + what + " (" + modeName() + ")" + skipped);
    else if (!activeComp()) status("Open a composition first");
    else status((skipped ? "Nothing eased" + skipped : "Select keyframes (or a layer with keys)"));
  }

  function startPreview() {
    if (previewTask !== null) return;
    previewStart = Date.now();
    try {
      G.__easeLabTick = function () {};
      previewTask = app.scheduleTask("__easeLabTick()", 50, true);
    } catch (e) {
      previewTask = null;
    }
  }
  function stopPreview() {
    if (previewTask === null) return;
    try { app.cancelTask(previewTask); } catch (e) {}
    previewTask = null;
  }

  undoBtn.onClick = undoCurve;
  redoBtn.onClick = redoCurve;
  mirrorBtn.onClick = function () {
    selectedTile = -1;
    commit(mirrored(working), false);
    if (autoBox.value) doApply("the mirrored curve");
    else status("Mirrored: " + curveText(working));
  };
  readBtn.onClick = function () {
    var c = null;
    try { c = readCurve(); } catch (e) {}
    if (!c) return status("Select two neighbouring keyframes whose value changes");
    selectedTile = -1;
    commit(c, false);
    status("Read " + curveText(c));
  };
  applyBtn.onClick = function () {
    var c = parseCurve(curveField.text);
    if (c && !sameCurve(c, working)) commit(c, false);
    doApply("the curve");
  };
  curveField.onChange = function () {
    var c = parseCurve(curveField.text);
    if (!c) {
      curveField.text = curveText(working);
      return status("Type four numbers: x1, y1, x2, y2");
    }
    selectedTile = -1;
    commit(c, false);
    if (autoBox.value) doApply("the curve");
  };
  modeList.onChange = autoBox.onClick = layerKeysBox.onClick = previewBox.onClick = function () {
    savePrefs();
  };
  groupList.onChange = function () {
    page = 0;
    refreshLibrary();
    savePrefs();
  };
  prevPage.onClick = function () {
    page = Math.max(0, page - 1);
    refreshLibrary();
  };
  nextPage.onClick = function () {
    page++;
    refreshLibrary();
  };
  accentList.onChange = function () {
    if (accentList.selection) accentName = accentList.selection.text;
    savePrefs();
  };
  saveBtn.onClick = function () {
    var name = cleanName(nameField.text);
    if (!name) return status("Type a name for the curve first");
    var i = findByName(userPresets, name);
    if (i >= 0) userPresets[i] = { name: name, curve: copyCurve(working) };
    else userPresets.push({ name: name, curve: copyCurve(working) });
    saveUser();
    groupList.selection = groupNames.length - 1;
    page = Math.floor(findByName(userPresets, name) / PAGE);
    refreshLibrary();
    selectedTile = findByName(userPresets, name) % PAGE;
    status((i >= 0 ? "Replaced" : "Saved") + " “" + name + "” in User");
  };
  deleteBtn.onClick = function () {
    var name = cleanName(nameField.text);
    var i = name ? findByName(userPresets, name) : -1;
    if (i < 0 && selectedTile >= 0 && isUserGroup()) i = page * PAGE + selectedTile;
    if (i < 0 || !userPresets[i]) return status("Click one of your presets (or type its name) first");
    var gone = userPresets.splice(i, 1)[0];
    saveUser();
    nameField.text = "";
    refreshLibrary();
    status("Deleted “" + gone.name + "”");
  };

  ui.onResizing = ui.onResize = function () {
    try { this.layout.resize(); } catch (e) {}
  };
  // The shortcut scripts run without the panel: pick up the curve Mirror saved and their status
  // when the pointer comes over the panel and before its buttons act. No timer: an idle panel
  // costs nothing.
  var lastStatusAt = (readSetting("status", {}) || {}).at || 0;
  function syncFromShortcuts() {
    if (drag) return;
    var st = readSetting("status", null);
    if (!st || !(st.at > lastStatusAt)) return;
    lastStatusAt = st.at;
    var saved = fixCurve((readSetting("prefs", {}) || {}).curve);
    if (saved && !sameCurve(saved, working)) {
      selectedTile = -1;
      commit(saved, false);
    }
    status(String(st.text || ""));
  }
  graph.addEventListener("mouseover", function () {
    try { syncFromShortcuts(); } catch (e) {}
  });
  statusText.addEventListener("mouseover", function () {
    try { syncFromShortcuts(); } catch (e) {}
  });
  // Every button and list first takes in what the shortcuts changed.
  (function wrap(list) {
    for (var i = 0; i < list.length; i++) {
      (function (c, key) {
        var fn = c[key];
        if (typeof fn !== "function") return;
        c[key] = function () {
          try { syncFromShortcuts(); } catch (e) {}
          return fn.apply(this, arguments);
        };
      })(list[i][0], list[i][1]);
    }
  })([[undoBtn, "onClick"], [redoBtn, "onClick"], [mirrorBtn, "onClick"], [readBtn, "onClick"], [applyBtn, "onClick"], [saveBtn, "onClick"]]);
  ui.onClose = function () {
    stopPreview();
  };

  // ---------------------------------------------------------------- start

  modeList.selection = prefs.mode >= 0 && prefs.mode < 4 ? prefs.mode : 0;
  autoBox.value = !!prefs.auto;
  layerKeysBox.value = prefs.layerKeys !== false;
  previewBox.value = prefs.preview !== false;
  accentList.selection = Math.max(0, accentNames.indexOf(accentName));
  groupList.selection = prefs.group >= 0 && prefs.group < groupNames.length ? prefs.group : 0;
  tabs.selection = easeTab;
  updateView();
  refreshLibrary();
  status("Select keyframes, then click a preset");
  ready = true;

  if (ui instanceof Window) {
    ui.center();
    ui.show();
  } else {
    ui.layout.layout(true);
  }
})(this);
