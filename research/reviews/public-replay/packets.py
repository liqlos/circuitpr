from pathlib import Path as P
import json,subprocess,random,re
ids=['737','1200','1204','1394','rustc-demangle-105','rust-url-1161','rust-url-1194']
rng=random.Random(190)
for j in range(6):
 d=P('blind'+str(j));d.mkdir(exist_ok=True)
 order=list(ids);rng.shuffle(order)
 (d/'order').write_text(' '.join(i.split('-')[-1] for i in order))
 for case in order:
  p=P(case);num=case.split('-')[-1];w=json.load(open(p/'result.json'))['witness']
  file=w['before']['path']
  diff=subprocess.check_output(['git','-C',p/'git','diff','-U6','refs/circuit/base','refs/circuit/head','--',file],text=True)
  diff=''.join(h for h in re.split('(?m)(?=^@@ )',diff) if '#[test]' not in h and 'mod tests' not in h and 'fn tests::' not in h)
  arm=(ids.index(case)+j)%3
  if arm==1:diff+='\n'+(p/'screen.txt').read_text()
  if arm==2:(d/(num+'.png')).write_bytes((p/'blind.png').read_bytes())
  (d/(num+'.md')).write_text(diff)
