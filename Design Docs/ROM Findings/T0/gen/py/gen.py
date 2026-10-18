import sys,csv,os,re; sys.path.insert(0,os.path.dirname(__file__))
from tree import *
from reg import *
OUT='findings/T0'
SPEC=['Units Only','Buildings Only','Desert Charge','Causes Fear','Anti-Cavalry','Elite Killer','Min Range 2','Fire then Move','First Strike','Frenzy','Plains Charge','No Counter','Rapid Fire','Seasoned Veteran','Scares Horses','Scout','Skirmish','(no string)','Volley','Woodsman','Zeal','Convert','Heal','Build','Improved Heal','Improved Convert','No Move & Attack','Hero Powers']
CIV={1:'Mongol',2:'Saracen',4:'British',8:'Frank',16:'Japanese'}
UT={0:'INF',1:'RGD',2:'CAV',3:'SIEGE',4:'BUILDING'}
AMMO={'arrow':1,'bolt':2,'spear':8,'axe':3,'javelin':4,'cannonball':5}
def load(h):
  return parse(open('rom/data/'+h,'rb').read())[0]
def flat(nodes):
  d={};multi=[]
  for n in nodes:
    k=nm(n.key); multi.append((k,n))
  return multi
# tech tree: unit -> (trained_at, line)
tt=load('0296276b'); train={}; resname={}; req={}
def walk(nodes):
  for k in nodes:
    if k.typ!='node': continue
    kv={nm(c.key):c for c in k.kids}
    for l in [c for c in k.kids if c.typ=='node' and nm(c.key)=='9102a88d']:
      d={nm(c.key):c.val for c in l.kids}
      tgt=nm(d.get('5ce1876a',0))
      act=nm(kv['action'].val) if 'action' in kv else ''
      if act=='Research': resname.setdefault(d['5ce1876a'],(nm(k.key),nm(kv['ca36b14a'].val) if 'ca36b14a' in kv else '',d.get('age')))
      else:
        train.setdefault(tgt,[]).append(dict(line=nm(k.key),at=nm(kv['ca36b14a'].val) if 'ca36b14a' in kv else '',age=d.get('age'),req=nm(d['42d8bb23']) if '42d8bb23' in d else '',civ=kv['civ'].val if 'civ' in kv else ''))
    walk(k.kids)
walk(tt); walk(load('e95cb7a6'))
UOUR={'Villager':'VILLAGER','Militia':'MILITIA','Scout_Cavalry':'SCOUT_CAVALRY','Archer':'ARCHERS','Skirmisher':'SKIRMISHERS','Light_Cavalry':'LIGHT_CAVALRY','Man_At_Arms':'MEN_AT_ARMS','Spearman':'SPEARMEN','Crossbowman':'CROSSBOWMEN','Elite_Skirmisher':'ELITE_SKIRMISHERS','Horse_Archer':'HORSE_ARCHERS','Longswordsman':'LONGSWORDSMEN','Pikeman':'PIKEMEN','Knight':'KNIGHTS','Camel':'CAMELS','Scorpion':'SCORPIONS','Battering_Ram':'BATTERING_RAMS','Onager':'ONAGERS','Monk':'MONKS','Berserker':'VIKING_BERSERKERS','Chinese_Cho_Ku_Nu':'CHINESE_CHU_KO_NU','Turkish_Janissary':'TURKISH_JANISSARIES','Persian_War_Elephant':'PERSIAN_WAR_ELEPHANTS','Celtic_Woad_Raider':'CELTIC_WOAD_RAIDERS','Knight_Templar':'KNIGHTS_TEMPLAR','Samurai':'SAMURAI','Throwing_Axeman':'THROWING_AXEMEN','Longbowman':'LONGBOWMEN','Mangudai':'MANGUDAI','Mameluke':'MAMELUKES','Two_Handed_Swordsman':'DOUBLE_HANDED_SWORDSMEN','Elite_Pikeman':'ELITE_PIKEMEN','Champion':'CHAMPIONS','Elite_Archer':'ELITE_ARCHERS','Arbalest':'ARBALESTERS','Expert_Skirmisher':'EXPERT_SKIRMISHERS','Heavy_Horse_Archer':'HEAVY_HORSE_ARCHERS','Hand_Cannoneer':'HAND_CANNONEERS','Cavalier':'CAVALIERS','Heavy_Camel':'HEAVY_CAMELS','Paladin':'PALADINS','Bombard_Cannon':'BOMBARD_CANNONS','Heavy_Scorpion':'HEAVY_SCORPIONS','Siege_Ram':'SIEGE_RAMS','Trebuchet':'TREBUCHET','Elite_Monk':'ELITE_MONKS','Elite_Berserker':'ELITE_VIKING_BERSERKERS','Elite_Cho_Ku_Nu':'ELITE_CHINESE_CHU_KO_NU','Elite_Janissary':'ELITE_TURKISH_JANISSARIES','Elite_War_Elephant':'ELITE_PERSIAN_WAR_ELEPHANTS','Elite_Woad_Raider':'ELITE_CELTIC_WOAD_RAIDERS','Elite_Knight_Templar':'ELITE_KNIGHTS_TEMPLAR','Elite_Samurai':'ELITE_SAMURAI','Elite_Throwing_Axeman':'ELITE_THROWING_AXEMEN','Elite_Longbowman':'ELITE_LONGBOWMEN','Elite_Mangudai':'ELITE_MANGUDAI','Elite_Mameluke':'ELITE_MAMELUKES','Joan':'JOAN_OF_ARC','Minamoto':'MINAMOTO_YOSHITSUNE','Genghis':'GENGHIS_KHAN','Saladin':'SALADIN','Richard':'RICHARD_THE_LIONHEART'}
BOUR={'TownCenter':'TOWN_CENTER','Barracks':'BARRACKS','Stable':'STABLE','Mill':'MILL','Farm':'FARM','Mine':'MINE','Tower':'TOWER','Archery_Range':'ARCHERY_RANGE','Blacksmith':'BLACKSMITH','Market':'MARKET','Church':'CHURCH','Siege_Workshop':'SIEGE_WORKSHOP','Castle':'CASTLE','University':'UNIVERSITY','Wonder':'WONDER'}
HEROES=('Joan','Minamoto','Genghis','Saladin','Richard')
# leaf research effects (ref/int values) -> unlock bookkeeping
UNLOCK={}   # unit -> [(research name, points)]
AREA={'sight':'units in hero sight','adj':'orthogonally adjacent units','de8fe2cb':'3x3 square around hero','9688e2ac':'hero + orthogonally adjacent units','18b7feac':'hero only'}
EFT={'friendly':'friendly','enemy':'enemy','discount':'unit cost discount (FUN_020e052c/020e0794)','13cf512a':'research cost discount (13cf512a; read by FUN_020f6ca0/020f6e90/020f709c/020f7238)'}
def heropowers(nodes):
  out=[]
  for n in nodes:
    if n.typ!='node' or nm(n.key)!='hero_power': continue
    kv={}
    for c in n.kids:
      v=c.val
      if c.typ=='ref': v=nm(v)
      kv[nm(c.key)]=(c.val if c.typ=='ref' else v,v)
    name=sname(kv['id'][0]) or kv['id'][1]
    cond=(sname(kv['1c41de96'][0]) or 'no string for %08x'%kv['1c41de96'][0]) if '1c41de96' in kv else ''
    desc=(sname(kv['description'][0]) or 'no string for %08x'%kv['description'][0]) if 'description' in kv else ''
    parts=['effect_type='+EFT.get(kv['effect_type'][1],kv['effect_type'][1]) if 'effect_type' in kv else '']
    parts.append('area='+(AREA.get(kv['e15689b9'][1],kv['e15689b9'][1]) if 'e15689b9' in kv else 'none given -> every live unit on the map (FUN_020d8300 default)'))
    for k in ('unit_type','condition','2c9609db','instant','att','def','hp','movement','range','food','gold'):
      if k in kv: parts.append('%s=%s'%({'2c9609db':'condition'}.get(k,k),kv[k][1]))
    out.append('%s [cond: %s] {%s} desc: %s'%(name,cond,', '.join(p for p in parts if p),desc))
  return out
def agemask(m): return '|'.join(str(a) for a in range(1,5) if m>>a&1)
def civs(m): return '|'.join(v for k,v in CIV.items() if m&k)
def unitinfo(e):
  f,_=gamefile(e['fid']); nodes=load(f)
  d={'file':f}; costs=[]; cur_age=None; specials=[]; other=[]
  for n in nodes:
    k=nm(n.key)
    if k=='specials': specials=[int(c.val) for c in n.kids]; continue
    if n.typ=='node': other.append('%s(node)'%k); continue
    v=n.val
    if n.typ=='ref': v=nm(v)
    elif n.typ=='str' and k!='name':
      try: v=int(v)
      except: v={'true':1,'false':0}.get(v,v)
    if k=='age_available': cur_age=v; d.setdefault('ages',[]).append(str(v)); continue
    if k in ('food_cost','gold_cost'):
      costs.append((cur_age,k,v)); d[k]=v; continue
    d[k]=v
  d['specials']=specials; d['filecosts']=costs
  return d
reg=registry()
U=[];B=[];H=[]
for e in reg:
  d=unitinfo(e); e['d']=d
  (B if e['f0c']==30 and d.get('unit_type')==4 or d.get('unit_type')==4 else U).append(e)
def fc(d):
  # per-age file costs "age:food/gold"
  out=[];cur={}
  for a,k,v in d['filecosts']: cur.setdefault(a,{})[k]=v
  return ';'.join('%s:%s/%s'%(a,c.get('food_cost',''),c.get('gold_cost','')) for a,c in cur.items())
def regcost(e):
  f=set(e['food']);g=set(e['gold'])
  return (e['food'][0] if len(f)==1 else '|'.join(map(str,e['food'])), e['gold'][0] if len(g)==1 else '|'.join(map(str,e['gold'])))
# techs
TOURN={'Loom':'LOOM','Town_Scouts':'TOWN_SCOUTS','Hard_Leather_Soles':'LEATHER_SOLES','Weaponsmiths':'WEAPONSMITHS','Town_Watch':'TOWN_WATCH','Wheelbarrow':'WHEELBARROW','Horse_Collar':'HORSE_COLLAR','Advanced_Mining':'ADV_MINING','Scale_Mail_Armor':'SCALE_MAIL','Scale_Barding_Armor':'SCALE_BARDING','Fletching':'FLETCHING','Padded_Archer_Armor':'PADDED_ARMOR','Forging':'FORGING','Tracking':'TRACKING','Cartography':'CARTOGRAPHY','Trading':'TRADING','Coinage':'COINAGE','Town_Patrol':'TOWN_PATROL','Hand_Cart':'HAND_CART','Heavy_Plow':'HEAVY_PLOW','Shaft_Mining':'SHAFT_MINING','Chain_Mail_Armor':'CHAIN_MAIL','Chain_Barding_Armor':'CHAIN_BARDING','Bodkin_Arrow':'BODKIN_ARROW','Leather_Archer_Armor':'LEATHER_ARMOR','Iron_Casting':'IRON_CASTING','Conscription':'CONSCRIPTION','Husbandry':'HUSBANDRY','Tournaments':'TOURNAMENTS','Banking':'BANKING','Merchant_Network':'MERCHANTS','Redemption':'REDEMPTION','Fervor':'FERVOR','Sanctity':'SANCTITY','Murder_Holes':'MURDER_HOLES','Masonry':'MASONRY','Crop_Rotation':'CROP_ROTATION','Plate_Mail_Armor':'PLATE_MAIL','Plate_Barding_Armor':'PLATE_BARDING','Bracers':'BRACERS','Ring_Archer_Armor':'RING_ARMOR','Blast_Furnace':'BLAST_FURNACE','Arena':'ARENA','Squires':'SQUIRES','Flaming_Arrows':'FLAMING_ARROWS','Sappers':'SAPPERS','Hoardings':'HOARDINGS','Spies':'SPIES','Guilds':'GUILDS','Atonement':'ATONEMENT','Block_Printing':'PRINTING','Illumination':'ILLUMINATION','Faith':'FAITH','Treadmill_Crane':'TREAD_CRANE','Siege_Engineers':'SIEGE_ENG','Architecture':'ARCHITECTURE','Chemistry':'CHEMISTRY','Ballistics':'BALLISTICS'}
STATK={'Sight':'kind0->stat0 Sight (flat add)','Defense':'kind1->stat5 Defense (% bonus)','Attack':'kind2->stat4 Attack (% bonus)','453b694a':'kind3 (Apply does nothing)','Heal':'kind4->stat1 Heal (% of base)','Convert':'kind5->stat2 Convert (% of base)','Move':'kind6->stat3 Move (flat add)','2dcb20a3':'kind7->stat6 (added to 33% special bonuses)','4dfb2545':'kind8->stat7 building attack_bonus (flat)','95b32e5a':'kind9->stat8 building attack (%)','b4b54bd5':'kind10->stat9 building defence_bonus (flat)','fc6d54ea':'kind11->stat10 building defence (%)'}
INC={'food':'type food -> player stat 18 (+% food income of every building, FUN_020dcd68)','gold':'type gold -> player stat 17 (+% gold income of every building, FUN_020dcc40)','mining':'type mining(7ee888b0) -> player stat 19 (+% gold income of Mines only, FUN_020dcc40)','relic':'type relic -> player stat 21 (+% relic gold, read by FUN_02075c9c/0209114c/020ff94c)','4e02ec61':'type 4e02ec61 -> player stat 20 (+% food income of Farms and Mills only, FUN_020dcd68)'}
def eff(n,rname=''):
  k=nm(n.key); parts=[]
  if n.typ!='node':
    v=nm(n.val) if n.typ=='ref' else n.val
    if k=='unlock_unit':
      UNLOCK.setdefault(v,[]).append((rname,2)); return 'unlock_unit[%s] (+2 unlock points; a locked unit is trainable at >=2, FUN_020f5ebc/020f8164)'%v
    if k=='half_unlock_unit':
      UNLOCK.setdefault(v,[]).append((rname,1)); return 'half_unlock_unit[%s] (+1 unlock point; needs 2 points total)'%v
    if k=='trade_rate':
      return 'trade_rate[%s] (raw %s%%; loaded as %s*256*16/1600 = %d (Q8) and subtracted from player market exchange rate +0x439c, FUN_020f80c4/020f7ff4/020fb278)'%(v,v,v,v*4096//1600)
    if k=='auto_sight':
      return 'auto_sight[%s] (reveals every enemy-team %s, FUN_020f7a00)'%(v,v)
    return '%s[%s]'%(k,v)
  units=[nm(c.val) for c in n.kids if nm(c.key)=='unit']
  kv={nm(c.key):(nm(c.val) if c.typ=='ref' else c.val) for c in n.kids if nm(c.key)!='unit'}
  if k=='8f0f6651':
    return 'StatUpgrade[target=%s cat=%s age=%s stat=%s value=%s key=%s]'%('|'.join(units) or 'ALL_OF_CAT',kv.get('157fca98','ALL(5)'),kv.get('058c949f','all(-1)'),STATK.get(kv.get('stat'),kv.get('stat')),kv.get('percent',kv.get('amount')),'percent' if 'percent' in kv else 'amount')
  if k=='income_upgrade':
    return 'income_upgrade[%s percent=%s] (flat +percentage points added to the stat; income = base + base*pct/100, FUN_020f8328/020f8234)'%(INC.get(kv.get('type'),kv.get('type')),kv.get('percent'))
  if k=='b462bc5d':
    t=kv.get('type')
    what={'Research':'research cost discount: food -> player stat 13, gold -> stat 14 (subtracted from research cost, FUN_020f6e90)','75fe2156':'market hire surcharge: food -> stat 15, gold -> stat 16; Market-hired units cost +(50 - stat16) gold (FUN_020dc42c)'}.get(t,t)
    return 'cost_modifier_b462bc5d[type=%s food=%s gold=%s] (%s; FUN_020f7c34/020f7b5c)'%(t,kv.get('food',0),kv.get('gold',0),what)
  if k=='unit_discount':
    return 'unit_discount[%s157fca98=%s food=%s gold=%s] (flat amount subtracted from cost: player stats 11(food)/12(gold), per category or per listed unit type)'%(('units='+'|'.join(units)+' ') if units else '',kv.get('157fca98','ALL'),kv.get('food',0),kv.get('gold',0))
  return '%s[%s%s]'%(k,('units='+'|'.join(units)+' ') if units else '',' '.join('%s=%s'%(a,b) for a,b in kv.items()))
# ---------------- techs + ages (first, so UNLOCK is filled before units) ----------------
TECHID_OUR={'0227fd80':'TREAD_CRANE','41bbc885':'MECH_GUILD'}
rnodes=load('2f724a3a')
TECHNAME={}
with open(OUT+'/techs.csv','w',newline='') as fh:
  w=csv.writer(fh); w.writerow(['rom_id','rom_name','our_name','age','researched_at','cost_food','cost_gold','effects_decoded','unlocks','flag_ba9a6bfe','desc_ref_e5c2ca0a','display_name','string_id','counts_toward_age_up','tree_leaf_name'])
  for top in rnodes:
    if nm(top.key)!='aeb8d83c': continue
    for r in top.kids:
      kv={};effn=[]
      for c in r.kids:
        if nm(c.key)=='effects': effn=list(c.kids)
        else: kv[nm(c.key)]=c.val
      rid=kv.get('a3180fa5'); tname,bld,age=resname.get(rid,('','',''))
      disp=sname(rid) or ''
      name=tname if (tname and not re.match('^[0-9a-f]{8}$',tname)) else (disp or tname)
      TECHNAME[rid]=name
      effs=[eff(x,name) for x in effn]
      unl=sorted(set([u for u,ls in train.items() for x in ls if x['req']==tname and tname]))
      unl2=['%s(+%d)'%(nm(x.val),2 if nm(x.key)=='unlock_unit' else 1) for x in effn if x.typ!='node' and nm(x.key) in ('unlock_unit','half_unlock_unit')]
      a=kv.get('age_available','')
      cnt='yes: counts toward leaving age %s'%a if a in (1,2,3) else ('no (age 4: no further age-up)' if a==4 else 'no (age %s never equals a player age; granted at game start, FUN_02106214/02106768)'%a)
      w.writerow(['%08x'%rid,name,TECHID_OUR.get('%08x'%rid,TOURN.get(tname,'')),a,nm(kv['building']) if 'building' in kv else '',kv.get('food_cost',''),kv.get('gold_cost',''),' ; '.join(effs),'|'.join(unl2+['tree-prereq-of:'+u for u in unl]),kv.get('economy',''),'%08x'%kv['e5c2ca0a'] if 'e5c2ca0a' in kv else '',disp,sid(rid) if sid(rid) is not None else '',cnt,tname or 'none (no tech-tree leaf targets this id)'])
with open(OUT+'/ages.csv','w',newline='') as fh:
  w=csv.writer(fh); w.writerow(['rom_id','rom_name','our_name','to_age','techs_required_c0aa4e2a','cost_food','cost_gold','c82eaf3f','which_techs_count','display_name'])
  OURA={2:'DARK_TO_FEUDAL',3:'FEUDAL_TO_CASTLE',4:'CASTLE_TO_IMPERIAL'}
  for top in rnodes:
    if nm(top.key)!='d4326e94': continue
    for a in top.kids:
      kv={nm(c.key):c.val for c in a.kids}
      to=kv['5dcb82b2']
      if to==1: wt='n/a (starting age; no age-up record is used for age 1)'
      else: wt='only researches whose age_available == %d (the current age) that the player has completed; counted by FUN_020f6188 (research+0x10 == player age +0x4390, done flag research+0x1a+player); c82eaf3f=required_buildings: also needs >= this many completed own buildings whose age bitmask lacks bit %d (value 0 here, so no effect)'%(to-1,to-2)
      w.writerow(['%08x'%kv['a3180fa5'],'age%d'%to,OURA.get(to,''),to,kv.get('required_technologies',''),kv.get('food_cost',''),kv.get('gold_cost',''),kv.get('required_buildings',''),wt,sname(kv['a3180fa5']) or ''])
# ---------------- units ----------------
BTRAIN={}; MKT={}
for e in B:
  f,_=gamefile(e['fid'])
  for nd in load(f):
    if nm(nd.key)=='units_trainable':
      for c in nd.kids: BTRAIN.setdefault(nm(c.key),[]).append(e['name'])
    if nm(nd.key)=='age' and nd.typ=='node':
      ag=[c.val for c in nd.kids if nm(c.key)=='age'][0]
      for c in nd.kids:
        if c.typ=='node':
          lst={'d4ef8312':'regular','fe11ca8e':'special'}.get(nm(c.key),nm(c.key))
          for u in c.kids: MKT.setdefault(nm(u.key),[]).append('%d:%s'%(ag,lst))
def flagsdec(d):
  o=[]
  if d.get('16d6e53e')!='': o.append('16d6e53e=%s -> CombatUnit+0x104 can_attack_after_moving (FUN_020dee44)'%d.get('16d6e53e'))
  if d.get('51a0c410','')!='': o.append('51a0c410=%s -> Unit+0xfa mounted flag (treated like CAV by FUN_020b9170/0203df88; NOT used by combat specials or GetMoveCost)'%d.get('51a0c410'))
  if d.get('46c8b10f','')!='': o.append('46c8b10f=%s -> WorldObj+0xca unconvertible (Monk::CanConvert requires 0)'%d.get('46c8b10f'))
  if d.get('locked','')!='': o.append('locked=%s -> WorldObj+0xcb; needs 2 unlock points from research'%d.get('locked'))
  if d.get('77ee9a9c','')!='': o.append('77ee9a9c=%s -> Unit+0xe8 graphics donor (battle-scene sprite set, FUN_0203ac4c)'%d.get('77ee9a9c'))
  if d.get('cc149044','')!='': o.append('cc149044=%s -> Unit+0xec battle-scene figure count (FUN_0203c170/0203c9d8)'%d.get('cc149044'))
  return ' ; '.join(o)
cols=['rom_id','rom_name','our_name','speed_move_points','range_max','range_min','atk','def','sight','cost_food','cost_gold','age','trained_at','promotes_to','unit_type','civ_mask','civs','abilities_raw','abilities_decoded','ammo_type','flag_16d6e53e','flag_46c8b10f_unconvertible','flag_51a0c410','flag_locked','base_unit_77ee9a9c','cc149044','registry_age_mask','file_costs_per_age','prereq_research','data_file','display_name','is_horse','flags_decoded','unlocked_by','market_hire']
AMMON={1:'arrow',2:'bolt',3:'axe',4:'javelin',5:'cannonball',6:'ecec4bb8',7:'af07c16f',8:'spear/04884208',9:'ramming'}
with open(OUT+'/units.csv','w',newline='') as fh:
  w=csv.writer(fh); w.writerow(cols)
  for e in U:
    d=e['d']; n=e['name']
    for k in ('16d6e53e','51a0c410','46c8b10f','locked','77ee9a9c','cc149044'): d.setdefault(k,'')
    our=UOUR.get(n,'')
    if n.rstrip('123') in HEROES and n!=n.rstrip('123'): our=UOUR[n.rstrip('123')]
    if n=='Joan1_Tutorial': our=''
    sp=d['specials']; raw=sum(1<<s for s in sp)
    t=train.get(n,[])
    rf,rg=regcost(e)
    ta=sorted(set([x['at'] for x in t if x['at']]+BTRAIN.get(n,[])))
    ut=d.get('unit_type')
    horse=1 if (ut==2 or d.get('51a0c410')==1) else 0
    ammo=d.get('ammo_type','')
    if ammo=='b51cda73': ammo='ramming'
    w.writerow(['%d'%e['i'],n,our,d.get('movement_points',''),d.get('attack_range',''),2 if 6 in sp else '',d.get('attack_strength',''),d.get('defence_strength',''),d.get('sight_points',''),rf,rg,'|'.join(d.get('ages',[])),'|'.join(ta),d.get('upgrade',''),'%d(%s)'%(ut,UT.get(ut,'?')) if 'unit_type' in d else '',e['f10'],civs(e['f10']),raw,'|'.join('%d:%s'%(s,SPEC[s]) for s in sp),ammo,d.get('16d6e53e',''),d.get('46c8b10f',''),d.get('51a0c410',''),d.get('locked',''),d.get('77ee9a9c',''),d.get('cc149044',''),agemask(e['f0c']),fc(d),'|'.join(sorted(set(x['req'] for x in t if x['req']))),d['file'],d.get('name',''),horse,flagsdec(d),'|'.join('%s(+%d)'%x for x in UNLOCK.get(n,[])),'|'.join(MKT.get(n,[]))])
# ---------------- heroes ----------------
HAGE={2:1,4:2,8:3,16:4}
BYN={e['name']:e for e in U}
def fileages(n): return set(int(a) for a in BYN[n]['d'].get('ages',[]))
ACTIVE={}
for h in HEROES:
  cur=h+'1'; act={1:cur}
  for a in (2,3,4):
    up=BYN[cur]['d'].get('upgrade','')
    if up and (a-1) in fileages(cur) and a not in fileages(cur): cur=up
    act[a]=cur
  for a,u in act.items(): ACTIVE.setdefault(u,[]).append(a)
with open(OUT+'/heroes.csv','w',newline='') as fh:
  w=csv.writer(fh); w.writerow(['rom_id','rom_name','our_name','age_registry_mask','age_index_from_mask','age_available_in_file','atk','def','speed_move_points','range','sight','cost_food','cost_gold','promotes_to','abilities_raw','abilities_decoded','data_file','active_in_ages_if_obtained_in_dark','hero_powers'])
  for e in U:
    n=e['name']
    if n.rstrip('123') not in HEROES and n!='Joan1_Tutorial': continue
    d=e['d']; sp=d['specials']
    w.writerow([e['i'],n,UOUR.get(n.rstrip('123'),'') if n!='Joan1_Tutorial' else '',e['f0c'],HAGE.get(e['f0c'],''),'|'.join(d.get('ages',[])),d.get('attack_strength',''),d.get('defence_strength',''),d.get('movement_points',''),d.get('attack_range',''),d.get('sight_points',''),*regcost(e),d.get('upgrade',''),sum(1<<s for s in sp),'|'.join('%d:%s'%(s,SPEC[s]) for s in sp),d['file'],'|'.join(map(str,ACTIVE.get(n,[]))) or 'none',' || '.join(heropowers(load(d['file'])))])
# ---------------- buildings ----------------
PLACE={'TownCenter':('0','>=6 tiles (FUN_0215c400 distance) from every other live Town Center and from map objects of type 6 in world list +0x2c8'),
 'Tower':('1','must be DIAGONALLY adjacent (+-1,+-1) to an own completed Town Center'),
 'Farm':('0','must be orthogonally adjacent to an own completed Mill; tile needs farms_allowed'),
 'Mill':('0','tile must hold resource type 0 or 7 (food); 1x1'),
 'Mine':('0','tile must hold resource type 1 (gold); tile needs mines_allowed'),
 'Castle':('0','2x2: anchor + (-1,0),(-1,-1),(0,-1); every tile needs castles_allowed (terrain+0x1e); needs an own completed Town Center somewhere'),
 'Wonder':('0','2x2: anchor + (-1,0),(-1,-1),(0,-1); every tile needs other_buildings_allowed (terrain+0x1f); needs an own completed Town Center somewhere')}
with open(OUT+'/buildings.csv','w',newline='') as fh:
  w=csv.writer(fh); w.writerow(['rom_id','rom_name','our_name','age','is_town_building','food_income','gold_income','defense_boost_pct','defense','cost_food','cost_gold','sight','footprint','atk','attack_range','attack_bonus','attack_range_bonus','units_trainable','registry_class_hash','registry_age_mask','file_costs_per_age','data_file','display_name','registry_class_name','placement_rule','market_hire_lists'])
  for e in B:
    d=e['d']; n=e['name']
    f,_=gamefile(e['fid']); ut=[]; mk=[]
    for nd in load(f):
      if nm(nd.key)=='units_trainable': ut=[nm(c.key) for c in nd.kids]
      if nm(nd.key)=='age' and nd.typ=='node':
        kv={nm(c.key):c for c in nd.kids}
        for c in nd.kids:
          if c.typ=='node': mk.append('age%d %s(special_chance=%s): %s'%(kv['age'].val,{'d4ef8312':'regular','fe11ca8e':'special'}.get(nm(c.key)),kv['special_chance'].val,'|'.join(nm(u.key) for u in c.kids)))
    tb,pr=PLACE.get(n,('1','must be orthogonally adjacent (0,+-1)/(+-1,0) to an own completed Town Center; tile needs other_buildings_allowed'))
    fp='2x2' if n in ('Castle','Wonder') else '1x1'
    w.writerow([e['i'],n,BOUR.get(n,''),'|'.join(d.get('ages',[])),tb,d.get('food_income',''),d.get('gold_income',''),d.get('defence_bonus',''),d.get('defence_strength',''),*regcost(e),d.get('sight_points',''),fp,d.get('attack_strength',''),d.get('attack_range',''),d.get('attack_bonus',''),d.get('attack_range_bonus',''),'|'.join(ut),'%08x'%e['cls'],agemask(e['f0c']),fc(d),d['file'],d.get('name',''),nm(e['cls']),pr,' ; '.join(mk)])
# ---------------- terrain ----------------
TN=['plains','desert','mountains','hills','forest','swamp','679e9fea','river','chasm','ford','road_plains','road_desert','road_hills','road_mountains','bridge','hills_desert','mountains_desert']
UIN=['Plains','Desert','Mountains','Hills','Forest','Swamp','Ocean','Rivers','Chasm','Ford','RoadPlains','RoadDesert','RoadHills','RoadMountains','Bridge','Hills','Mountains']
TOUR=['PLAINS','DESERT','MOUNTAIN','HILLS','FOREST','SWAMP','OCEAN','RIVER','','FORD','PLAINS_ROAD','DESERT_ROAD','HILLS_ROAD','MOUNTAIN_ROAD','BRIDGE','DESERT_HILLS','DESERT_MOUNTAIN']
tnodes=load('6e8a9d4a'); tmap={nm(n.key):{nm(c.key):c.val for c in n.kids} for n in tnodes}
def B_(v): return {'true':1,'false':0}.get(v,v)
with open(OUT+'/terrain.csv','w',newline='') as fh:
  w=csv.writer(fh); w.writerow(['rom_id','rom_name','our_name','move_cost','sight_cost','defense_boost_pct','range_mod','sight_bonus','farms_allowed','mines_allowed','castles_allowed','other_buildings_allowed','flag_0dce6960','specials_ui_raw','impassable_siege','impassable_cavalry','desert_charge_applies','plains_charge_applies','woodsman_applies','scout_move_cost_2','ui_name','tree_node_name','scout_effective_cost','ship_only'])
  for i,t in enumerate(TN):
    r=tmap[t]; mc=int(r['movement_cost'])
    scout=-1 if (mc==-1 or i==5) else (2 if i in (2,3,4) else mc)
    w.writerow([i,UIN[i],TOUR[i],r['movement_cost'],r['880c4b85'],r['00fb0153'],r['range_modifier'],r['8138682a'],B_(r['farms_allowed']),B_(r['mines_allowed']),B_(r['castles_allowed']),B_(r['other_buildings_allowed']),B_(r['0dce6960']),r.get('specials',''),1 if i in (2,5,9,16) else (1 if r['movement_cost']=='-1' else 0),1 if i==5 else (1 if r['movement_cost']=='-1' else 0),1 if i in (1,11) else 0,1 if i in (0,10) else 0,1 if i==4 else 0,1 if i in (2,3,4,5) else 0,UIN[i],t,scout,1 if i==6 else 0])
