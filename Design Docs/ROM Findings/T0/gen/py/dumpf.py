import sys,os; sys.path.insert(0,os.path.dirname(__file__))
from tree import *
for f in sys.argv[1:]:
  print('=====',f); print('\n'.join(show(parse(open('rom/data/'+f,'rb').read())[0])))
