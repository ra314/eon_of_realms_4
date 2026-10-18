import sys,itertools
def h(s):
  x=0
  for c in s.encode(): x=(c+(x<<6)+(x<<16)-x)&0xffffffff
  return x
T={int(a,16) for a in sys.argv[1].split(',')}
words=sys.argv[2].split()
for n in (1,2,3):
  for combo in itertools.product(words,repeat=n):
    s='_'.join(combo)
    for v in (s,s.upper(),s.title().replace('_','_')):
      if h(v) in T: print(hex(h(v)),v)
