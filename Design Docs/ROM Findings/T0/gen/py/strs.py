import struct,os
def _load(f):
  p='rom/data_lz/'+f
  return open(p if os.path.exists(p) else 'rom/data/'+f,'rb').read()
TREE=_load('5bd5bf80'); BANK=_load('6343aad3')
def decode(n):
  base=struct.unpack_from('<I',BANK,n*4)[0]
  ln=struct.unpack_from('<H',BANK,base)[0]
  cnt=(ln&0x7fff)*2
  src=BANK[base+2:]; out=bytearray(); p=0; bi=0; byte=0; bits=0
  while len(out)<cnt:
    if bits==0: byte=src[bi]; bi+=1; bits=8
    b=byte&0x80; byte=(byte<<1)&0xff; bits-=1
    if not b:
      if TREE[p]&1: out.append(TREE[p+1]); p=0
      else: p=TREE[p+1]*3
    else:
      if TREE[p]&2: out.append(TREE[p+2]); p=0
      else: p=TREE[p+2]*3
  return out.decode('utf-16le',errors='replace')
NSTR=struct.unpack_from('<I',BANK,0)[0]//4
def txt(n):
  s=decode(n); o=[]
  for ch in s:
    c=ord(ch)
    if c==0: o.append(' ')
    elif 1<=c<=0x3f: o.append(chr(c+0x20))
    elif 0x40<=c<=0x59: o.append(chr(c+0x21))
    else: o.append('{%x}'%c)
  return ''.join(o)
