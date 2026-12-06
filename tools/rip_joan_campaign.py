#!/usr/bin/env python3
"""Rips the original game's tutorial campaign (Joan of Arc, six missions) from the unpacked ROM.

Usage: python3 -I tools/rip_joan_campaign.py [DECOMP_DIR]   (default: ../Decomp)

Reads, never writes, DECOMP_DIR (the ROM workspace: rom/arm9.bin, rom/data/*, notes/game_text.md).
Writes, for mission N in 1..6:
  Maps/joan/joanN.txt                              the map, in this game's map format
  aok-engine/data/missions/joan/joanN.ron          the mission (players, goals, map)
  aok-engine/data/missions/joan/joanN.script.json  the mission script and everything it names

The original runs each mission's map script as compiled ARM code (map-script table at arm9
0x0219e828; see Decomp/notes/formats.md). This tool decodes those functions instruction by
instruction into a small bytecode that `aok_engine::mission_script` runs: calls of the script
primitives with constant arguments, compares, branches, returns and a few memory slots. Nothing is
restructured, so control flow is the original's exactly. Arguments that name unit, building or
tech kinds are turned into this game's names; every other hash (areas, tags, states, goals) stays
a number.
"""

import json
import os
import re
import struct
import sys

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DECOMP = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(REPO, '..', 'Decomp'))

ARM9 = open(os.path.join(DECOMP, 'rom', 'arm9.bin'), 'rb').read()
BASE = 0x02000000


def u32(addr):
    return struct.unpack_from('<I', ARM9, addr - BASE)[0]


def sdbm(s):
    h = 0
    for c in s.encode('latin1'):
        h = (c + (h << 6) + (h << 16) - h) & 0xffffffff
    return h


# --- Missions --------------------------------------------------------------------------------

MAP_SCRIPT_TABLE = 0x0219e828
# The campaign's story, by mission: briefing string ids, the goal summary, the closing text.
STORY = {
    1: (range(2073, 2079), 2079, range(2080, 2083)),
    2: (range(2085, 2087), 2087, range(2088, 2090)),
    3: (range(2092, 2094), 2094, range(2095, 2097)),
    4: (range(2099, 2101), 2101, range(2102, 2105)),
    5: (range(2107, 2113), 2113, range(2114, 2118)),
    6: (range(2122, 2126), 2126, list(range(2127, 2129)) + list(range(2130, 2135))),
}
# Map hash (u32 at 0xc of the map file) → (mission number, title string id).
MISSIONS = {0x46ae7663 + i: (i + 1, 226 + i) for i in range(6)}

# --- Script primitives (arm9 addresses; Decomp/notes/functions.md) -------------------------------
# name, argument count, which arguments are kind names: 'unit', 'building', 'any', 'tech', 'item'.
PRIMS = {
    0x020c3930: ('Flag', 1, {}),
    0x020c38dc: ('SetFlag', 2, {}),
    0x020c3988: ('Rand', 1, {}),
    0x020c9220: ('StateOn', 1, {}),
    0x020c91a8: ('StateIs', 2, {}),
    0x020c91dc: ('StateDays', 1, {}),
    0x020c9678: ('Day', 1, {}),
    0x020c94a0: ('IsTurn', 1, {}),
    0x020c942c: ('Alive', 1, {}),
    0x020c9400: ('Dead', 1, {}),
    0x020c8ca4: ('Count', 1, {}),
    0x020c8cf4: ('AvgHp', 1, {}),
    0x020c9b94: ('DistToArea', 2, {}),
    0x020c9a74: ('PlayerDistToArea', 2, {}),
    0x020c977c: ('DistGroups', 2, {}),
    0x020c8d84: ('CountKind', 2, {1: 'any'}),
    0x020c92e8: ('HasKind', 2, {1: 'any'}),
    0x020c92bc: ('NoKind', 2, {1: 'any'}),
    0x020c8b1c: ('RelicsHeld', 1, {}),
    0x020c8a40: ('Age', 1, {}),
    0x020c8aa8: ('ChurchHoldsRelic', 2, {}),
    0x020c9014: ('CarriesRelic', 1, {}),
    0x020c925c: ('GoalMet', 1, {}),
    0x020c9458: ('Created', 1, {}),
    0x020c9518: ('Researched', 2, {1: 'tech'}),
    0x020c95a8: ('Food', 1, {}),
    0x020c9610: ('Gold', 1, {}),
    0x020c8758: ('SpawnOne', 4, {0: 'any'}),
    0x020c8660: ('Spawn', 5, {1: 'any'}),
    0x020c8138: ('SetStat', 3, {}),
    0x020c7f54: ('Mark', 3, {}),
    0x020c7e08: ('MarkUnits', 3, {}),
    0x020c7cf8: ('Goal', 2, {}),
    0x020c7818: ('Say', 2, {}),
    0x020c774c: ('Ask', 3, {}),
    0x020c7690: ('Ask', 3, {}),
    0x020c74ec: ('SayImage', 3, {}),
    0x020c7344: ('CameraGroup', 1, {}),
    0x020c7214: ('CameraArea', 1, {}),
    0x020c70bc: ('Lose', 0, {}),
    0x020c6e9c: ('AiMove', 3, {}),
    0x020c6ad0: ('AiAttack', 2, {}),
    0x020c6620: ('AiGuard', 2, {}),
    0x020c6348: ('AiGuardPoint', 2, {}),
    0x020c6068: ('AiBuild', 3, {1: 'building'}),
    0x020c5588: ('SetCanTrain', 2, {}),
    0x020c5460: ('SetCanResearch', 2, {}),
    0x020c5178: ('SetBlackmap', 2, {}),
    0x020c4e9c: ('SetTownCenterCap', 2, {}),
    0x020c3f64: ('SetPowersDisabled', 2, {}),
    0x020c3d28: ('SetFocus', 2, {}),
    0x020c4d80: ('SetState', 2, {}),
    0x020c4c74: ('TagKind', 4, {1: 'any'}),
    0x020c4a44: ('TagUnitsNear', 5, {}),
    0x020c4854: ('TagBuildingsNear', 5, {}),
    0x020c4518: ('MoveGroup', 2, {}),
    0x020c41f4: ('AddResources', 3, {}),
    0x020c3ac8: ('Face', 2, {}),
    0x020c5e8c: ('PlaceItem', 3, {0: 'item'}),
}

COND = ['eq', 'ne', 'cs', 'cc', 'mi', 'pl', 'vs', 'vc', 'hi', 'ls', 'ge', 'lt', 'gt', 'le', '', 'nv']


def decode(addr):
    """One ARM instruction as (mnemonic, cond, fields); only the forms the map scripts use."""
    w = u32(addr)
    cond = COND[w >> 28]
    if (w & 0x0ffffff0) == 0x012fff10:
        return ('bx', cond, {'rm': w & 15})
    kind = (w >> 25) & 7
    if kind == 5:
        off = w & 0xffffff
        if off & 0x800000:
            off -= 1 << 24
        return ('bl' if w & (1 << 24) else 'b', cond, {'to': addr + 8 + off * 4})
    if kind == 4:
        return ('ldm' if w & (1 << 20) else 'stm', cond, {})
    if kind in (0, 1) and not (kind == 0 and (w & 0x90) == 0x90):
        op = (w >> 21) & 15
        s = (w >> 20) & 1
        rn, rd = (w >> 16) & 15, (w >> 12) & 15
        if kind == 1:
            rot = ((w >> 8) & 15) * 2
            imm = w & 0xff
            val = ((imm >> rot) | (imm << (32 - rot))) & 0xffffffff if rot else imm
            src = ('imm', val)
        else:
            if w & 0xff0:
                raise ValueError('shifted register at %08x' % addr)
            src = ('reg', w & 15)
        name = {13: 'mov', 15: 'mvn', 10: 'cmp', 4: 'add', 2: 'sub'}.get(op)
        if name is None:
            raise ValueError('data op %d at %08x' % (op, addr))
        return (name, cond, {'rd': rd, 'rn': rn, 'src': src, 's': s})
    if kind in (2, 3):
        if kind == 3:
            raise ValueError('register offset at %08x' % addr)
        load = (w >> 20) & 1
        byte = (w >> 22) & 1
        up = (w >> 23) & 1
        rn, rd = (w >> 16) & 15, (w >> 12) & 15
        off = w & 0xfff
        return ('ldr' if load else 'str', cond,
                {'rn': rn, 'rd': rd, 'off': off if up else -off, 'w': 1 if byte else 4})
    if kind == 0 and (w & 0x90) == 0x90 and (w >> 5) & 3 == 1 and (w >> 22) & 1:
        load = (w >> 20) & 1
        rn, rd = (w >> 16) & 15, (w >> 12) & 15
        off = ((w >> 4) & 0xf0) | (w & 15)
        return ('ldr' if load else 'str', cond, {'rn': rn, 'rd': rd, 'off': off, 'w': 2})
    raise ValueError('unknown instruction %08x at %08x' % (w, addr))


def disassemble(start):
    """The function's reachable instructions in address order. The compiler puts literal pools
    between blocks, after unconditional branches, so this follows control flow rather than
    reading linearly."""
    seen = {}
    todo = [start]
    while todo:
        addr = todo.pop()
        while addr not in seen:
            ins = decode(addr)
            seen[addr] = ins
            name, cond, f = ins
            if name == 'b':
                todo.append(f['to'])
            ends = name == 'bx' or name == 'b' or name == 'ldm' and u32(addr) & (1 << 15)
            if ends and cond == '':
                break
            addr += 4
    return [(a,) + seen[a] for a in sorted(seen)]


def translate(start):
    """The bytecode of one map script; each op is a list (see aok_engine::mission_script::Op)."""
    ins = disassemble(start)
    ops = []          # (addr, op)
    regs = {}         # register → constant
    stack0 = None     # the word stored at [sp] before a call: its fifth argument
    incoming = {}     # branch target → register states arriving there
    falls = True
    for addr, name, cond, f in ins:
        if addr in incoming:
            states = incoming.pop(addr) + ([dict(regs)] if falls else [])
            regs = {k: v for k, v in states[0].items() if all(s.get(k, None) == v for s in states)}
        falls = True
        if name in ('stm',) or name in ('add', 'sub') and f['rd'] == 13:
            continue
        if name == 'ldm':
            if u32(addr) & (1 << 15):
                ops.append((addr, ['ret', cond]))
                falls = cond != ''
            continue
        if name == 'bx':
            ops.append((addr, ['ret', cond]))
            falls = cond != ''
            continue
        if name in ('mov', 'mvn'):
            kind, v = f['src']
            if kind == 'imm':
                regs[f['rd']] = v if name == 'mov' else (~v) & 0xffffffff
            elif v in regs:
                regs[f['rd']] = regs[v]
            elif f['rd'] == 4 and v == 0:
                ops.append((addr, ['mov4']))
                regs.pop(4, None)
            else:
                raise ValueError('register move at %08x' % addr)
            if f['s']:
                ops.append((addr, ['cmp', f['rd'], 0]))
            continue
        if name == 'cmp':
            kind, v = f['src']
            ops.append((addr, ['cmp', f['rn'], v if kind == 'imm' else regs[v]]))
            continue
        if name == 'ldr':
            if f['rn'] == 15 and f['w'] == 4:
                regs[f['rd']] = u32(addr + 8 + f['off'])
            elif f['off'] == 0 and f['rn'] in regs and f['rd'] == 0:
                ops.append((addr, ['load', regs[f['rn']], f['w']]))
                regs.pop(0, None)
            else:
                raise ValueError('load at %08x' % addr)
            continue
        if name == 'str':
            if f['rn'] == 13 and f['off'] == 0:
                stack0 = regs.get(f['rd'])
            elif f['off'] == 0 and f['rn'] in regs and f['rd'] == 0:
                ops.append((addr, ['store', regs[f['rn']], f['w']]))
            else:
                raise ValueError('store at %08x' % addr)
            continue
        if name == 'b':
            assert f['to'] > addr, 'backward branch at %08x' % addr
            ops.append((addr, ['b', cond, f['to']]))
            incoming.setdefault(f['to'], []).append(dict(regs))
            falls = cond != ''
            continue
        if name == 'bl':
            prim = PRIMS.get(f['to'])
            if prim is None:
                raise ValueError('call of %08x at %08x' % (f['to'], addr))
            pname, n, _ = prim
            args = [regs.get(i) for i in range(min(n, 4))] + ([stack0] if n == 5 else [])
            if any(a is None for a in args):
                raise ValueError('non-constant argument at %08x' % addr)
            ops.append((addr, ['call', f['to'], args]))
            for r in (0, 1, 2, 3, 12):
                regs.pop(r, None)
            stack0 = None
            continue
        raise ValueError('%s at %08x' % (name, addr))
    # Branch targets → op indices (a target may be an instruction that emitted no op).
    index = {}
    for i, (a, _) in enumerate(ops):
        index.setdefault(a, i)
    addrs = sorted(index)

    def target(a):
        for x in addrs:
            if x >= a:
                return index[x]
        return len(ops)

    for _, op in ops:
        if op[0] == 'b':
            op[2] = target(op[2])
    return [op for _, op in ops]


# --- Names -------------------------------------------------------------------------------------

def read_csv(name):
    rows = []
    with open(os.path.join(REPO, 'Design Docs', name), encoding='utf-8') as f:
        head = f.readline().rstrip('\n').split(',')
        for line in f:
            cells = line.rstrip('\n').split(',')
            rows.append(dict(zip(head, cells)))
    return rows


# The campaign's own characters. This game plays each as a unit kind it has (the one the
# original draws it with, or the closest), with the original's stats and name on top: new unit
# kinds would change the trained RL models' inputs (aok-rl/src/encode.rs).
CHARACTERS = {
    'C_Jean': ('JEAN_DE_METZ', 'KNIGHTS', 'Jean de Metz'),
    'C_EarlTalbot': ('EARL_TALBOT', 'LONGSWORDSMEN', 'Earl Talbot'),
    'C_Dauphin': ('DAUPHIN', 'MILITIA', 'The Dauphin'),
    'C_TradeCart': ('TRADE_CART', 'VILLAGER', 'Trade Cart'),
}
# Joan as the tutorial's first mission has her (Joan1_Tutorial) is this game's Joan in the Dark Age.
CAMPAIGN_UNITS = {rom: c[0] for rom, c in CHARACTERS.items()}
CAMPAIGN_UNITS['Joan1_Tutorial'] = 'JOAN_OF_ARC'


def unit_def(rom_name):
    """The original's stats for a unit: its registry entry (arm9, 0x34 bytes: +4 name, +0x2c game
    file) → the data file (table at 0x02193dcc) → its property tree."""
    want = rom_name.encode() + b'\0'
    words = struct.unpack_from('<%dI' % (len(ARM9) // 4), ARM9)
    for at in [m.start() for m in re.finditer(re.escape(want), ARM9)]:
        if at % 4:
            continue
        for i, w in enumerate(words):
            if w != BASE + at:
                continue
            entry = BASE + 4 * i - 4
            fid = struct.unpack_from('<H', ARM9, entry + 0x2c - BASE)[0]
            data = os.path.join(DECOMP, 'rom', 'data', '%08x' % u32(0x02193dcc + fid * 8 + 4))
            if not os.path.exists(data):
                continue
            x = open(data, 'rb').read()
            if x[:4] != bytes.fromhex('c5e2ae01'):
                continue
            props = {}
            o = 0xc
            while o + 12 <= len(x):
                k, t, n = struct.unpack_from('<IHH', x, o)
                if t == 0 and not n:
                    o = (o + 9 + x[o + 8] + 3) & ~3
                    continue
                props.setdefault(k, struct.unpack_from('<i', x, o + 8)[0])
                o += 12
            return {'atk': props[0x6f460078], 'def': props[0x4a042ed0],
                    'speed': props[0xa950f473], 'sight': props[0xe531bba5]}
    raise KeyError('no unit definition for %s' % rom_name)


UNITS = {r['rom_name']: r['our_name'] for r in read_csv('units.csv') if r['our_name']}
UNITS.update(CAMPAIGN_UNITS)
BUILDINGS = {r['rom_name']: r['our_name'] for r in read_csv('buildings.csv') if r['our_name']}
TECHS = {int(r['rom_id'], 16): r['our_name'] for r in read_csv('techs.csv') if r['our_name']}
TECH_STRINGS = {int(r['string_id']): r['our_name'] for r in read_csv('techs.csv')
                if r['our_name'] and r.get('string_id', '').isdigit()}
TERRAIN = {int(r['rom_id']): r['our_name'] for r in read_csv('terrain.csv')}
KIND_HASH = {}
for rom, ours in UNITS.items():
    KIND_HASH[sdbm(rom)] = ('unit', ours)
for rom, ours in BUILDINGS.items():
    KIND_HASH[sdbm(rom)] = ('building', ours)
ITEMS = {sdbm('PLACEABLE_RELIC'): 'RELIC'}


def kind_name(h, want):
    if want == 'tech':
        return TECH_STRINGS[h]
    if want == 'item':
        return ITEMS[h]
    k = KIND_HASH.get(h)
    if k is None:
        raise KeyError('unknown kind hash %08x' % h)
    if want != 'any' and k[0] != want:
        raise KeyError('%08x is a %s, wanted a %s' % (h, k[0], want))
    return k[1]


# --- Text --------------------------------------------------------------------------------------

STRINGS = {}
with open(os.path.join(DECOMP, 'notes', 'game_text.md'), encoding='utf-8') as f:
    part = None
    for line in f:
        if line.startswith('## Part'):
            part = line
        m = re.match(r'^(\d+)\. (.*)$', line.rstrip('\n'))
        if m and part and 'Part 1B' in part:
            STRINGS.setdefault(int(m.group(1)), m.group(2))

# String bank key (sdbm of the STRING_ name) → id, for goals (arm9 0x0219054c).
STRING_KEYS = {}
for i in range(3617):
    STRING_KEYS.setdefault(u32(0x0219054c + 4 * i), i)


def text(i):
    return STRINGS.get(i, '').strip()


# --- Map files ---------------------------------------------------------------------------------

def parse_tree(x, o=0x14):
    def one(o):
        k, t, n = struct.unpack_from('<IHH', x, o)
        if n:
            o2, ch = o + 12, []
            for _ in range(n):
                e, o2 = one(o2)
                ch.append(e)
            return (k, 'node', ch), o2
        if t == 0:
            n = x[o + 8]
            return (k, 'str', x[o + 9:o + 9 + n].decode('latin1')), (o + 9 + n + 3) & ~3
        if t in (1, 3):
            return (k, 'int', struct.unpack_from('<i', x, o + 8)[0]), o + 12
        if t == 6:
            return (k, 'ref', struct.unpack_from('<I', x, o + 8)[0]), o + 12
        if t == 5:
            return (k, 'pt', struct.unpack_from('<ii', x, o + 8)), o + 16
        if t == 4:
            a, b = struct.unpack_from('<ii', x, o + 8)
            return (k, 'pt', (a >> 8, b >> 8)), o + 16
        raise ValueError('type %d at %x' % (t, o))
    out = []
    while o + 8 <= len(x):
        e, o = one(o)
        out.append(e)
    return out


K_POS = 0x41080f75
K_TAG1, K_TAG2 = 0x00691a3b, 0xffc3defa
K_PLAYER = sdbm('player')
K_AREA_TAG = 0x2e1ead2b
K_GOAL, K_BONUS = 0xef47ce13, 0x7887de53
K_RESEARCH = sdbm('research')
SETTINGS = {
    0x4733ccbd: 'team', 0x1bebc19d: 'food', 0x4a6f919f: 'gold', 0x9ef51100: 'age',
    0xe5a97265: 'fog', 0x73359621: 'blackmap', 0x34021a6a: 'can_research',
    0x25cda21f: 'can_build', 0x5ce46139: 'can_train', 0x5102d14c: 'no_income',
    0xe2003517: 'unit_cap', 0xc5ad5c02: 'town_center_cap',
}
AGES = {1: 'Dark', 2: 'Feudal', 3: 'Castle', 4: 'Imperial'}


def find_map(h):
    data = os.path.join(DECOMP, 'rom', 'data')
    for f in sorted(os.listdir(data)):
        with open(os.path.join(data, f), 'rb') as fh:
            head = fh.read(16)
        if len(head) == 16 and head[8:12] == bytes.fromhex('2bad1e2e') and \
                struct.unpack_from('<I', head, 12)[0] == h:
            return open(os.path.join(data, f), 'rb').read()
    raise FileNotFoundError('map %08x' % h)


def rip(map_hash, number, title_id, script_addr):
    tree = {k: v for k, t, v in parse_tree(find_map(map_hash))}
    rows = [v for k, t, v in tree[0xb47be8bd]]
    width, height = len(rows[0]), len(rows)
    terrain = [[TERRAIN[ord(c) - ord('a')] for c in row] for row in rows]

    # Players (the map lists four; the scripts use the first two).
    players = []
    for k, t, v in tree[0x92810e65][:2]:
        p = {'techs': []}
        for kk, tt, vv in v:
            if kk == K_RESEARCH:
                p['techs'].append(TECHS[vv])
            elif kk in SETTINGS:
                p[SETTINGS[kk]] = vv
        p['age'] = AGES[p['age']]
        players.append(p)

    # Objects: start positions per player, and the tags the script knows them by. The map format
    # holds one object per tile, so a unit standing on a building is placed by the script.
    starts = [{}, {}]
    tags = []
    units_on_buildings = []
    building_tiles = set()
    for k, t, v in tree[0x5458da82]:
        fields = {kk: vv for kk, tt, vv in v}
        if any(sdbm(b) == k for b in BUILDINGS):
            building_tiles.add(fields[K_POS])
    for k, t, v in tree[0x5458da82]:
        fields = {kk: vv for kk, tt, vv in v}
        owner = fields.get(K_PLAYER, 0)
        x, y = fields[K_POS]
        rom = None
        for name in list(UNITS) + list(BUILDINGS):
            if sdbm(name) == k:
                rom = name
        if rom is None:
            raise KeyError('object %08x' % k)
        ours = UNITS.get(rom) or BUILDINGS[rom]
        kind = 'HERO' if ours == 'JOAN_OF_ARC' else ours
        character = None
        if rom in CHARACTERS:
            character, kind, _ = CHARACTERS[rom]
        t1, t2 = fields.get(K_TAG1, 0), fields.get(K_TAG2, 0)
        tag = {'pos': [x, y], 'building': rom in BUILDINGS, 'tags': [t1, t2]}
        if character:
            tag['character'] = character
        if rom not in BUILDINGS and (x, y) in building_tiles:
            tag.update(kind=kind, player=owner)
            units_on_buildings.append(tag)
            continue
        starts[owner]['(%d, %d)' % (x, y)] = kind
        if t1 or t2 or character:
            tags.append(tag)

    resources = {}
    for k, t, v in (tree.get(0xc261a352) or []):
        name = {sdbm('wheat'): 'FOOD', sdbm('gold'): 'GOLD', sdbm('relic'): 'RELIC'}[k]
        resources['(%d, %d)' % v] = name

    areas = {}
    for k, t, v in tree[0xcbc3895a][0][2]:
        fields = {kk: vv for kk, tt, vv in v}
        areas.setdefault(fields[K_AREA_TAG], []).append(list(fields[K_POS]))

    goals = []
    for k, t, v in tree[0xb0beb720]:
        sid = STRING_KEYS[v]
        goals.append({'key': v, 'text': text(sid), 'bonus': k == K_BONUS})

    # The script: bytecode with kind names resolved; the text it shows.
    code = translate(script_addr)
    shown = set()
    for op in code:
        if op[0] != 'call':
            continue
        name, n, kinds = PRIMS[op[1]]
        op[1] = name
        for i, want in kinds.items():
            op[2][i] = kind_name(op[2][i], want)
        if name in ('Say', 'Ask', 'SayImage'):
            # The original credits Jean's lament for Joan in mission 2 to Jelme (2795), a
            # character of the Genghis Khan campaign: a slip for Jean de Metz (2794).
            if op[2][0] == 2795:
                op[2][0] = 2794
            shown.update(op[2][:2])
    strings = {str(i): text(i) for i in sorted(shown)}

    title = text(title_id)
    mid = 'joan%d' % number
    map_doc = {
        'description': 'Joan of Arc %d: %s (the original game\'s tutorial campaign).' % (number, title),
        'is_legacy': True,
        'map_size': '(%d, %d)' % (width, height),
        'game_map': terrain,
        'resources': resources,
        'spawn_positions': starts,
        'fixed_positions': True,
        'scripted': True,
    }
    script_doc = {
        'mission': mid,
        'characters': CHARACTER_DOC,
        'areas': {str(k): v for k, v in sorted(areas.items())},
        'tags': tags,
        'units_on_buildings': units_on_buildings,
        'strings': strings,
        'code': code,
    }
    return mid, title, players, goals, map_doc, script_doc


def ron_strings(lines):
    return '[\n%s\n    ]' % '\n'.join('        %s,' % json.dumps(text(i), ensure_ascii=False)
                                     for i in lines)


def ron_mission(mid, number, title, players, goals):
    """The mission's RON record (aok_engine::mission::MissionFile)."""
    def seat(i, p):
        switches = [
            'can_train: %s' % str(bool(p.get('can_train'))).lower(),
            'can_research: %s' % str(bool(p.get('can_research'))).lower(),
            'can_build: %s' % str(bool(p.get('can_build'))).lower(),
            'income: %s' % str(not p.get('no_income')).lower(),
        ]
        if p.get('town_center_cap', -1) >= 0:
            switches.append('town_center_cap: Some(%d)' % p['town_center_cap'])
        if p.get('unit_cap', -1) >= 0:
            switches.append('unit_cap: Some(%d)' % p['unit_cap'])
        lines = ['        (']
        lines.append('            civ: "%s",' % ('FRANKS' if i == 0 else 'BRITONS'))
        # Every computer seat runs the original's AI with the default personality
        # (AIManager ctor 0x021717b4: table entry 0, Attila1 = Attila Easy).
        lines.append('            controller: %s,' % (
            'Human' if i == 0 else 'Ai(personality: DsAttila, difficulty: Easy)'))
        lines.append('            team: %d,' % (i + 1))
        lines.append('            resources: Some((food: %d, gold: %d)),' % (p['food'], p['gold']))
        lines.append('            age: Some(%s),' % p['age'])
        if p['techs']:
            lines.append('            techs: [%s],' % ', '.join('"%s"' % t for t in p['techs']))
        lines.append('            switches: Some((%s)),' % ', '.join(switches))
        lines.append('        ),')
        return '\n'.join(lines)

    human = players[0]
    out = ['// Generated by tools/rip_joan_campaign.py from the original game: its tutorial',
           '// campaign, mission %d. Do not edit; rerun the tool.' % number,
           '(',
           '    id: "%s",' % mid,
           '    title: "%s",' % title,
           '    summary: %s,' % json.dumps(text(STORY[number][1]), ensure_ascii=False),
           '    briefing: %s,' % ron_strings(STORY[number][0]),
           '    debriefing: %s,' % ron_strings(STORY[number][2]),
           '    map: "joan/%s",' % mid,
           '    seed: %d,' % number,
           '    starting_age: %s,' % human['age'],
           '    blackmap: %s,' % str(bool(human.get('blackmap'))).lower(),
           '    fog_of_war: %s,' % str(bool(human.get('fog'))).lower(),
           '    script: Some("%s"),' % mid,
           '    players: [']
    out += [seat(i, p) for i, p in enumerate(players)]
    out.append('    ],')
    out.append('    objectives: [')
    for g in goals:
        out.append('        (text: %s, role: %s, kind: Script(key: %d)),'
                   % (json.dumps(g['text'], ensure_ascii=False), 'Bonus' if g['bonus'] else 'Primary', g['key']))
    out.append('    ],')
    out.append(')')
    return '\n'.join(out) + '\n'


CHARACTER_DOC = {
    c[0]: dict(kind=c[1], name=c[2], **unit_def(rom)) for rom, c in CHARACTERS.items()
}


def main():
    maps_dir = os.path.join(REPO, 'Maps', 'joan')
    missions_dir = os.path.join(REPO, 'aok-engine', 'data', 'missions', 'joan')
    os.makedirs(maps_dir, exist_ok=True)
    os.makedirs(missions_dir, exist_ok=True)
    for i in range(73):
        h, _, _, fn = struct.unpack_from('<IHHI', ARM9, MAP_SCRIPT_TABLE - BASE + 12 * i)
        if h not in MISSIONS:
            continue
        number, title_id = MISSIONS[h]
        mid, title, players, goals, map_doc, script_doc = rip(h, number, title_id, fn & ~1)
        with open(os.path.join(maps_dir, mid + '.txt'), 'w') as f:
            json.dump(map_doc, f, indent=1)
            f.write('\n')
        with open(os.path.join(missions_dir, mid + '.script.json'), 'w') as f:
            json.dump(script_doc, f, separators=(',', ':'))
            f.write('\n')
        with open(os.path.join(missions_dir, mid + '.ron'), 'w') as f:
            f.write(ron_mission(mid, number, title, players, goals))
        print('%s  %-32s %5d ops  %3d lines  %2d areas' % (
            mid, title, len(script_doc['code']), len(script_doc['strings']), len(script_doc['areas'])))


if __name__ == '__main__':
    main()
