import struct
A=open('rom/arm9.bin','rb').read()
def r(addr,n): o=addr-0x02000000; return A[o:o+n]
def u32(addr): return struct.unpack('<I',r(addr,4))[0]
def cstr(addr):
  o=addr-0x02000000; e=A.index(b'\0',o); return A[o:e].decode()
def gamefile(i):
  # game file index -> data file name (table at 0x02193dcc, 8-byte entries: size|flags, hash)
  sz,h=struct.unpack('<II',r(0x02193dcc+i*8,8)); return '%08x'%h, sz
def registry():
  out=[]
  for i in range(u32(0x0219e7b0)):
    e=r(0x021a373c+i*0x34,0x34)
    h,np,cls,c,d=struct.unpack_from('<IIIII',e)
    out.append(dict(i=i,hash=h,name=cstr(np),cls=cls,f10=d,f0c=c,food=struct.unpack_from('<4H',e,0x14),gold=struct.unpack_from('<4H',e,0x1c),x24=struct.unpack_from('<I',e,0x24)[0],gfx=struct.unpack_from('<I',e,0x28)[0],fid=struct.unpack_from('<H',e,0x2c)[0],x2e=struct.unpack_from('<H',e,0x2e)[0],x30=struct.unpack_from('<I',e,0x30)[0]))
  return out
