# print decomp of a function with DAT_ literals substituted by value (and name if hash known)
import sys,re,struct; sys.path.insert(0,sys.argv[1]+'/py')
from tree import NAMES,nm
A=open('rom/arm9.bin','rb').read()
def val(a):
  o=a-0x02000000
  if 0<=o<len(A)-4: return struct.unpack_from('<I',A,o)[0]
  return None
for addr in sys.argv[2:]:
  src=open('decomp/arm9/%08x.c'%int(addr,16)).read()
  def rep(m):
    v=val(int(m.group(1),16))
    if v is None: return m.group(0)
    s='0x%x'%v
    if v in NAMES: s+='/*%s*/'%NAMES[v]
    return s
  print(re.sub(r'DAT_([0-9a-f]{8})',rep,src))
