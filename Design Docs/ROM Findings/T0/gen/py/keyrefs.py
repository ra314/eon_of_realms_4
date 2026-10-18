import sys,re,struct,bisect; sys.path.insert(0,sys.argv[1]+'/py')
from tree import NAMES,nm
A=open('rom/arm9.bin','rb').read()
idx=[l.split('\t') for l in open('decomp/arm9/index.tsv') if not l.startswith('addr')]
starts=sorted((int(r[0],16),int(r[2]) if r[2].isdigit() else 0,r[1]) for r in idx if re.match('^[0-9a-f]{8}$',r[0]))
ss=[s[0] for s in starts]
def func(a):
  i=bisect.bisect_right(ss,a)-1
  # literal pool after function; approximate: function containing or preceding
  return starts[i] if i>=0 else None
for k in sys.argv[2:]:
  v=struct.pack('<I',int(k,16) if re.match('^[0-9a-f]{8}$',k) else __import__('tree').sdbm(k.encode()))
  hits=[m.start()+0x02000000 for m in re.finditer(re.escape(v),A) if m.start()%4==0]
  print(k, nm(struct.unpack('<I',v)[0]), ' '.join('%x(%s)'%(h,func(h)[2] if func(h) else '?') for h in hits))
