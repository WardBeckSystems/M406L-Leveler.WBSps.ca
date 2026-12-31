/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The face of the M406L Leveler (DSP (Digital Signal Processing) Modules Audit 2026-12-13, 2026|59, item 1.4;
 * XTM.WBSps.ca#119; was LEV-1): a slow AGC (Automatic Gain Control) that rides commentators, callers, remote guests
 * and IFB (Interruptible Foldback) returns to a loudness target in seconds, in LUFS (Loudness Units relative to Full
 * Scale). The DSP is this repository's rust/ (wbs-leveler), the insert "M406L" of Ward-Beck-Plugin-Core, run by the
 * Audio Tap (/api/racks); its output flow is `<source>.Leveled`.
 *
 *   the yellow label    8 letters the user writes (click: the dot keyboard)
 *   `-23 LUFS`          the red screen: TARGET, exact (the knob is coarse)
 *   `+6.5 dB`           the red screen: the gain it gives now in decibels (+ lifts, − cuts; HOLD in a pause)
 *   TARGET              −24 … −16 LUFS, the big knob
 *   `MAX GAIN` · GATE   0 … 15 decibels either way · −70 … −30 LUFS (quieter is a pause: the gain holds)
 *   RISE · FALL         1 … 30 seconds: how fast the gain goes up · comes down
 *   the square VU       (Volume Unit meter) the output against TARGET: 0 VU = on target
 *   HOLD                the amber lamp: a pause, the gain holds
 *   IN                  the red key: in / out (out: straight through)
 *
 * Why a separate file: each module face has its own file. Used by: the XTM (Ward-Beck XTM console) src/views/level-view.ts (the LEVEL rack).
 */

import type { InsertFace, Panel, Setting } from '../../src/modules/insert-rack';
import { keyName } from '../../src/modules/insert-kit';
import type { TapeStore } from '../../src/modules/masking-tape';
import { dotName } from '../../src/views/xtm/lib/dot-name';

/** The width of the panel and its centre line, millimetres; the left and right columns. Why: one module wide, as the M406B. */
const WIDTH = 55.49, CENTRE = WIDTH / 2, LEFT = 15, RIGHT = 40.5;

/** The M406L panel. Why: the faces are data (src/modules/insert-face.ts). */
const PANEL: Panel = {
  width: WIDTH, top: 196, bottom: 20,
  items: [
    { kind: 'html', key: 'label', at: [CENTRE, 186], width: 52 },
    { kind: 'html', key: 'target', at: [CENTRE, 175], width: 52 },
    { kind: 'html', key: 'gain', at: [CENTRE, 165], width: 52 },
    { kind: 'knob', key: 'target_lufs', label: 'TARGET', at: [CENTRE, 143], diameter: 16, barrel: true, minimum: -24, maximum: -16, step: 0.5, unit: 'LUFS', ticks: 9, scale: [[-24, '-24'], [-22, '-22'], [-20, '-20'], [-18, '-18'], [-16, '-16']] },
    { kind: 'text', at: [CENTRE, 125], text: 'TARGET LUFS' },
    { kind: 'knob', key: 'max_gain_db', label: 'MAX GAIN', at: [LEFT, 110], diameter: 12, minimum: 0, maximum: 15, step: 0.5, unit: 'dB', ticks: 4, scale: [[0, '0'], [6, '6'], [15, '15']] },
    { kind: 'text', at: [LEFT, 96], text: 'MAX ±dB', size: 2 },
    { kind: 'knob', key: 'gate_lufs', label: 'GATE', at: [RIGHT, 110], diameter: 12, minimum: -70, maximum: -30, step: 1, unit: 'LUFS', ticks: 5, scale: [[-70, '-70'], [-50, '-50'], [-30, '-30']] },
    { kind: 'text', at: [RIGHT, 96], text: 'GATE LUFS', size: 2 },
    { kind: 'knob', key: 'rise_s', label: 'RISE', at: [LEFT, 84], diameter: 12, minimum: 1, maximum: 30, log: true, step: 0.5, unit: 's', ticks: 4, scale: [[1, '1'], [3, '3'], [10, '10'], [30, '30']] },
    { kind: 'text', at: [LEFT, 70], text: 'RISE s', size: 2 },
    { kind: 'knob', key: 'fall_s', label: 'FALL', at: [RIGHT, 84], diameter: 12, minimum: 1, maximum: 30, log: true, step: 0.5, unit: 's', ticks: 4, scale: [[1, '1'], [3, '3'], [10, '10'], [30, '30']] },
    { kind: 'text', at: [RIGHT, 70], text: 'FALL s', size: 2 },
    // the output against TARGET on the small square VU, the module's width
    { kind: 'vu', at: [CENTRE, 50], width: 40, height: 28, meter: 'vu', square: true },
    { kind: 'led', label: 'HOLD (a pause: the gain holds)', at: [LEFT, 33], colour: 'amber', meter: 'hold' },
    { kind: 'text', at: [LEFT, 27], text: 'HOLD', size: 2.2 },
    { kind: 'led', label: 'IN', at: [RIGHT, 40], colour: 'red', meter: 'lamp' },
    { kind: 'wire', from: [RIGHT, 40], to: [RIGHT, 31] },
    { kind: 'push', key: 'insert', label: 'IN (lit: leveling)', at: [RIGHT, 31], diameter: 9, colour: 'red' },
    // its short name letter over letter beside the key (user, 2026-12-13: every on key named as the M466's `EQ` / `INS`)
    keyName('LEV', [RIGHT, 31]),
  ],
};

/** Gives a loudness as the screen shows it (-23.0 LUFS). Why: the knob is coarse; the screen is exact. */
const lufs = (loudness: number) => `${loudness < 0 ? '-' : ' '}${Math.abs(loudness).toFixed(1)} LUFS`;
/** Gives the gain in decibels as the screen shows it (a sign, one decimal and the unit; HLD in a pause, blank with no Tap). */
const gain = (meters: Record<string, unknown> | null) => {
  const gainDecibels = meters?.gain_db;
  if (typeof gainDecibels !== 'number') return '';
  const shown = `${gainDecibels > 0 ? '+' : gainDecibels < 0 ? '-' : ' '}${Math.abs(gainDecibels).toFixed(1)} dB`;
  return meters?.hold ? `HLD${shown.replace(' dB', '')}` : shown;
};

/**
 * Makes an M406L face with id `id`; `labels` keeps the yellow labels (the rack's store, kept in the statebase).
 * Why: the LEVEL rack puts ten in its second rack.
 */
export function makeLevelerFace(id: string, labels: TapeStore, rackBreak = false): InsertFace {
  return {
    id, signalType: 'dynamics', label: 'LEVELER', groups: [], panel: PANEL, rackBreak,
    // The VU: how far the output is from TARGET (0 VU = on target); rests low with no programme.
    meters: (live) => (live ? { ...live.meters, vu: typeof live.meters.off_target_lu === 'number' ? live.meters.off_target_lu : -30 } : {}),
    html: (settings: Record<string, Setting>) => ({
      // The user's name for the module (user, yellow = user label, 8 letters); blank shows the model.
      label: `<span class="lv-label" data-level-label="${id}" role="button" tabindex="0" title="Click: name it (8 letters)">${dotName(labels.text[id] || id, 8, 'lv-dm', 'yellow')}</span>`,
      target: dotName(lufs(+(settings.target_lufs ?? -23)), 10, 'lv-dm'),
      gain: dotName('', 10, 'lv-dm').replace('<span class="dm-name', '<span data-ir-screen="gain" data-ir-cols="10" class="dm-name'),
    }),
    screens: (meters) => ({ gain: gain(meters) }),
  };
}
