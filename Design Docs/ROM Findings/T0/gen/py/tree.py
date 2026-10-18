import struct,re,os
def sdbm(s):
  h=0
  for c in s: h=(c+(h<<6)+(h<<16)-h)&0xffffffff
  return h
NAMES={}
def addname(w):
  for v in (w,):
    NAMES.setdefault(sdbm(v.encode()),v)
_a=open('rom/arm9.bin','rb').read()
for m in re.finditer(rb'[A-Za-z_][A-Za-z0-9_]{2,40}',_a): addname(m.group().decode())
for w in """attack_bonus attack_range attack_range_bonus civ convert_rate defence_bonus defence_strength effect_type food food_cost food_income gold_cost gold_income heal_rate hero_power hp icon id movement movement_points name range sight_points special special_chance unit_type units_trainable upgrade age age_available build damage strength att def gold locked attack_strength""".split(): addname(w)
def nm(h): return NAMES.get(h,'%08x'%h)
class Node:
  def __init__(s,key,typ,val,off): s.key=key;s.typ=typ;s.val=val;s.off=off;s.kids=[]
  def __repr__(s): return f'{nm(s.key)}={s.val!r}'
def parse(x,base=0):
  pass
  cnt=struct.unpack_from('<H',x,6)[0]
  o=12
  def one(o):
    k,t=struct.unpack_from('<II',x,o)
    if t&0xffff==0 and t>>16:
      n=Node(k,'node',t>>16,o); o+=12
      for i in range(t>>16):
        c,o=one(o); n.kids.append(c)
      return n,o
    if t==0:
      l=x[o+8]; s=x[o+9:o+9+l].decode('latin1'); o2=(o+9+l+3)&~3
      return Node(k,'str',s,o),o2
    if t in (1,3,6):
      v=struct.unpack_from('<I',x,o+8)[0]
      if t==1 and v>=0x80000000: v-=1<<32
      return Node(k,{1:'int',3:'bool',6:'ref'}[t],v,o),o+12
    if t==7: return Node(k,'tag',None,o),o+8
    raise ValueError('type %x at %x'%(t,o))
  out=[]
  while o<len(x) and len(out)<cnt:
    n,o=one(o); out.append(n)
  return out,o
def show(nodes,ind=0,out=None):
  out=out if out is not None else []
  for n in nodes:
    if n.typ=='node': out.append('  '*ind+f'[{nm(n.key)}] ({n.val})'); show(n.kids,ind+1,out)
    elif n.typ=='ref': out.append('  '*ind+f'{nm(n.key)} = &{nm(n.val)}')
    elif n.typ=='tag': out.append('  '*ind+f'{nm(n.key)}')
    else: out.append('  '*ind+f'{nm(n.key)} = {n.val!r}')
  return out
import os as _os
_sf=_os.path.join(_os.path.dirname(__file__),'..','allstrings.txt')
if _os.path.exists(_sf):
  for _l in open(_sf,encoding='utf-8'):
    _s=_l.rstrip('\n').split('\t',1)[-1]
    if len(_s)>40: continue
    for _v in {_s,_s.replace(' ','_'),_s.replace(' ',''),_s.replace('-','_').replace(' ','_'),_s.replace('-',''),_s.replace('-','').replace(' ','_')}:
      NAMES.setdefault(sdbm(_v.encode()),_v)
for _w in "stat unit building effects research age INF CAV RGD SIEGE BUILDING ALL instant description friendly sight enemy ammo_type".split(): addname(_w)
for _w in "unit_discount income_upgrade Defense Sight percent amount movement_cost range_modifier farms_allowed mines_allowed castles_allowed other_buildings_allowed plains desert mountains hills forest swamp chasm river ford road_plains road_desert road_hills road_mountains bridge hills_desert mountains_desert arrow bolt spear axe javelin cannonball Mongol Saracen British Frank Japanese".split(): addname(_w)
# string-id hash table (arm9 0x0219054c, 0xe21 u32 hashes; index = string id, built by FUN_02036f78)
_STRS={}
if _os.path.exists(_sf):
  for _l in open(_sf,encoding='utf-8'):
    _i,_s=_l.rstrip('\n').split('\t',1); _STRS[int(_i)]=_s
_SH={}
for _i in range(0xe21):
  _SH.setdefault(struct.unpack_from('<I',_a,0x0219054c-0x02000000+4*_i)[0],_i)
def sid(h): return _SH.get(h)
def sname(h):
  i=_SH.get(h); return _STRS.get(i) if i is not None else None
# names recovered by sdbm brute force in this session (semantics match the code that reads them)
for _w in "unlock_unit half_unlock_unit trade_rate auto_sight mining required_technologies required_buildings economy discount condition tc ramming".split(): addname(_w)
