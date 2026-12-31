import json,glob,os,re,shutil,struct
ROOT='/home/topi/scratchpad/wg'
DATA=ROOT+'/data/data/minecraft'
GEN=ROOT+'/gendata/generated'
OUT='/home/topi/Projects/oxglt/oxglt-worldgen'
os.makedirs(OUT+'/data/vanilla/worldgen/placed_feature',exist_ok=True)
os.makedirs(OUT+'/data/vanilla/worldgen/feature',exist_ok=True)
os.makedirs(OUT+'/data/vanilla/worldgen/block_state_provider',exist_ok=True)
os.makedirs(OUT+'/data/vanilla/tags/block',exist_ok=True)

pf_dir=DATA+'/worldgen/placed_feature'
feat_dir=DATA+'/worldgen/feature'
prov_dir=DATA+'/worldgen/block_state_provider'
tag_dir=DATA+'/tags/block'
pf_files={os.path.relpath(p,pf_dir)[:-5]:p for p in glob.glob(pf_dir+'/**/*.json',recursive=True)}
feat_files={os.path.relpath(p,feat_dir)[:-5]:p for p in glob.glob(feat_dir+'/**/*.json',recursive=True)}
prov_files={os.path.relpath(p,prov_dir)[:-5]:p for p in glob.glob(prov_dir+'/**/*.json',recursive=True)}
tag_files={os.path.basename(p)[:-5]:p for p in glob.glob(tag_dir+'/*.json')}

# biome data
biomes={}
for p in glob.glob(GEN+'/data/minecraft/worldgen/biome/*.json'):
 biomes[os.path.basename(p)[:-5]]=json.load(open(p))
params=json.load(open(GEN+'/reports/biome_parameters/minecraft/overworld.json'))['biomes']
ow_order=[]
seen=set()
for e in params:
 b=e['biome'].split(':')[1]
 if b not in seen:
  seen.add(b); ow_order.append(b)
nether_order=['nether_wastes','soul_sand_valley','crimson_forest','warped_forest','basalt_deltas']
end_order=['the_end','end_highlands','end_midlands','small_end_islands','end_barrens']
all_order=ow_order+nether_order+end_order
print('overworld biomes',len(ow_order))

used_pf=set(); used_feat=set(); used_prov=set(); tags=set()
missing=[]

def load_json_file(path):
 return json.load(open(path))

def add_tag(name):
 name=name.removeprefix('minecraft:')
 if name.startswith('#'): name=name[1:]
 if name not in tags:
  tags.add(name)

def scan_general(o, key=None):
 """Collect tags and provider references anywhere in a config."""
 if isinstance(o,dict):
  for k,v in o.items():
   if k in ('tag',) and isinstance(v,str): add_tag(v)
   if isinstance(v,str) and v.startswith('#'): add_tag(v)
   if isinstance(v,str) and ('provider' in k or k in ('to_place','fallback','source','state_provider','block_provider','ground_state','trunk_provider','foliage_provider','cap_provider','stem_provider','fluid','barrier','root_state_provider','hanging_root_state_provider')):
    nm=v.removeprefix('minecraft:')
    if nm in prov_files: add_prov(nm)
   scan_general(v,k)
 elif isinstance(o,list):
  for x in o: scan_general(x,key)

def resolve_feature_holder(v):
 if isinstance(v,str):
  nm=v.removeprefix('minecraft:')
  if nm in feat_files: add_feat(nm)
  else: missing.append(('feature',nm))
 elif isinstance(v,dict):
  if 'type' in v:
   add_feature_config(v)
  else:
   # maybe a PlacedFeature-like wrapper? shouldn't happen
   add_feature_config(v)

def resolve_placed_holder(v):
 if isinstance(v,str):
  nm=v.removeprefix('minecraft:')
  if nm in pf_files: add_pf(nm)
  else: missing.append(('placed',nm))
 elif isinstance(v,dict):
  if 'placement' in v or 'feature' in v:
   # direct PlacedFeature object
   if 'feature' in v: resolve_feature_holder(v['feature'])
   for m in v.get('placement',[]): resolve_placement(m)
  else:
   missing.append(('placed_obj',list(v.keys())[:3]))
 else:
  missing.append(('placed_type',type(v).__name__))

def resolve_provider_holder(v):
 if isinstance(v,str):
  nm=v.removeprefix('minecraft:')
  if nm in prov_files: add_prov(nm)
  else:
   missing.append(('provider?',nm))
 elif isinstance(v,dict):
  # direct block state or provider config
  if v.get('type') == 'minecraft:rule_based' or ('rules' in v and 'type' in v): add_provider_config(v)
  scan_general(v)
  scan_placement_refs(v)
 elif isinstance(v,list):
  missing.append(('provider_list',v[:2]))

def scan_placement_refs(o):
 """Scan any nested providers/tags/placed refs in predicates and modifiers."""
 if isinstance(o,dict):
  for k,v in o.items():
   if isinstance(v,str) and v.startswith('#'): add_tag(v)
   if k=='tag' and isinstance(v,str): add_tag(v)
   if isinstance(v,str):
    nm=v.removeprefix('minecraft:')
    if nm in prov_files and ('provider' in k or k in ('to_place','fallback','source','state_provider','block_provider','ground_state','default_state')):
     add_prov(nm)
   scan_placement_refs(v)
 elif isinstance(o,list):
  for x in o: scan_placement_refs(x)

def resolve_placement(m):
 if not isinstance(m,dict): return
 t=m.get('type','')
 if t=='minecraft:randomly_selected':
  for p in m.get('placements',[]): resolve_placement(p)
 elif t=='minecraft:cuboid':
  pass
 scan_placement_refs(m)

def add_prov(name):
 if name in used_prov: return
 used_prov.add(name)
 d=load_json_file(prov_files[name])
 add_provider_config(d)

def add_provider_config(d):
 scan_general(d)
 if isinstance(d,dict):
  t=d.get('type','')
  if t=='minecraft:noise':
   for s in d.get('states',[]): pass
  elif t=='minecraft:dual_noise':
   pass
  elif t=='minecraft:name': pass
  # nested randomized_int source / rule_based rules handled recursively
  def walk_prov(o):
   if isinstance(o,dict):
    if isinstance(o.get('source'),dict): add_provider_config(o['source'])
    elif isinstance(o.get('source'),str):
     nm=o['source'].removeprefix('minecraft:')
     if nm in prov_files: add_prov(nm)
    if o.get('type')=='minecraft:rule_based':
     if isinstance(o.get('fallback'),str):
      nm=o['fallback'].removeprefix('minecraft:')
      if nm in prov_files: add_prov(nm)
     for r in o.get('rules',[]):
      if isinstance(r.get('then'),str):
       nm=r['then'].removeprefix('minecraft:')
       if nm in prov_files: add_prov(nm)
    for v in o.values(): walk_prov(v)
   elif isinstance(o,list):
    for x in o: walk_prov(x)
  walk_prov(d)
  scan_placement_refs(d)

def add_pf(name):
 if name in used_pf: return
 used_pf.add(name)
 d=load_json_file(pf_files[name])
 resolve_feature_holder(d.get('feature'))
 for m in d.get('placement',[]): resolve_placement(m)

def add_feat(name):
 if name in used_feat: return
 used_feat.add(name)
 d=load_json_file(feat_files[name])
 add_feature_config(d)

def add_feature_config(d):
 if not isinstance(d,dict):
  missing.append(('featcfg_type',type(d).__name__)); return
 t=d.get('type','')
 scan_general(d)
 scan_placement_refs(d)
 # provider-y fields
 for k,v in d.items():
  if isinstance(v,str):
   nm=v.removeprefix('minecraft:')
   if nm in prov_files and (('provider' in k) or k in ('to_place','fallback','source','ground_state')):
    add_prov(nm)
  elif isinstance(v,dict) and 'type' not in v and ('id' in v or 'Name' in v):
   pass
 if t=='minecraft:random_selector':
  resolve_placed_holder(d.get('default'))
  for e in d.get('features',[]):
   resolve_placed_holder(e.get('feature'))
 elif t in ('minecraft:random_boolean_selector',):
  resolve_placed_holder(d.get('feature_true'))
  resolve_placed_holder(d.get('feature_false'))
 elif t in ('minecraft:sequence','minecraft:simple_random_selector','minecraft:overlay'):
  for e in d.get('features',[]): resolve_placed_holder(e)
 elif t=='minecraft:weighted_random_selector':
  for e in d.get('features',[]): resolve_placed_holder(e.get('data'))
 elif t=='minecraft:root_system':
  resolve_placed_holder(d.get('feature'))
 elif t in ('minecraft:vegetation_patch','minecraft:waterlogged_vegetation_patch'):
  resolve_placed_holder(d.get('vegetation_feature'))
 elif t in ('minecraft:coral_tree','minecraft:coral_claw'):
  resolve_placed_holder(d.get('feature'))
 # generic nested feature-config objects in lists/keys (e.g. future wrappers)
 for k,v in d.items():
  if k in ('feature',) and t not in ('minecraft:root_system','minecraft:coral_tree','minecraft:coral_claw'):
   pass

# initial placed features from all dimension biomes
for b in all_order:
 d=biomes[b]
 for step in d.get('features',[]):
  for f in step:
   nm=f.split(':')[1]
   if nm in pf_files: add_pf(nm)
   else: missing.append(('biome_pf',nm))

# placed features referenced from structure template pools
import glob as _glob
for _p in _glob.glob(GEN + '/data/minecraft/worldgen/template_pool/**/*.json', recursive=True):
 _d=json.load(open(_p))
 def _walk_pool(o):
  if isinstance(o,dict):
   if o.get('element_type')=='minecraft:feature_pool_element':
    _f=o.get('feature','').removeprefix('minecraft:')
    if _f in pf_files: add_pf(_f)
    else: missing.append(('pool_pf',_f))
   for _v in o.values(): _walk_pool(_v)
  elif isinstance(o,list):
   for _v in o: _walk_pool(_v)
 _walk_pool(_d)
print('placed',len(used_pf),'feat',len(used_feat),'prov',len(used_prov),'tags',len(tags),'missing',missing[:20])
# copy files
for n in used_pf:
 dst=OUT+'/data/vanilla/worldgen/placed_feature/'+n+'.json'; os.makedirs(os.path.dirname(dst),exist_ok=True); shutil.copyfile(pf_files[n], dst)
for n in used_feat:
 dst=OUT+'/data/vanilla/worldgen/feature/'+n+'.json'; os.makedirs(os.path.dirname(dst),exist_ok=True); shutil.copyfile(feat_files[n], dst)
for n in used_prov:
 dst=OUT+'/data/vanilla/worldgen/block_state_provider/'+n+'.json'; os.makedirs(os.path.dirname(dst),exist_ok=True); shutil.copyfile(prov_files[n], dst)
for n in tags:
 if n in tag_files:
  dst=OUT+'/data/vanilla/tags/block/'+n+'.json'; os.makedirs(os.path.dirname(dst),exist_ok=True); shutil.copyfile(tag_files[n], dst)

# ---------------- FeatureSorter ----------------
class FD:
 __slots__=('fi','step','name')
 def __init__(self,fi,step,name): self.fi=fi; self.step=step; self.name=name
 def key(self): return (self.step,self.fi)
 def __eq__(self,o): return isinstance(o,FD) and self.fi==o.fi and self.step==o.step
 def __hash__(self): return hash((self.fi,self.step))
def fd_key(x): return (x.step,x.fi)

def build_feature_sorter(order):
 feature_index={}
 next_idx=0
 edges={}
 max_step=0
 for bname in order:
  d=biomes[bname]
  fl=[]
  steps=d.get('features',[])
  max_step=max(max_step,len(steps))
  for si,step in enumerate(steps):
   for fname in step:
    fname=fname.split(':')[1]
    if fname not in feature_index:
     feature_index[fname]=next_idx; next_idx+=1
    fl.append(FD(feature_index[fname],si,fname))
  for i in range(len(fl)):
   cur=fl[i]
   if cur not in edges: edges[cur]=[]
   if i<len(fl)-1:
    edges[cur].append(fl[i+1])
 for k in edges:
  seen=set(); arr=[]
  for v in sorted(edges[k], key=fd_key):
   kk=(v.fi,v.step)
   if kk not in seen:
    seen.add(kk); arr.append(v)
  edges[k]=arr
 discovered=set(); visiting=set(); sorted_features=[]
 def dfs(cur):
  if cur in discovered: return False
  if cur in visiting: raise Exception('feature cycle')
  visiting.add(cur)
  for nxt in edges.get(cur,[]):
   if dfs(nxt): return True
  visiting.remove(cur)
  discovered.add(cur)
  sorted_features.append(cur)
  return False
 for cur in sorted(edges.keys(), key=fd_key):
  if cur not in discovered:
   dfs(cur)
 sorted_features.reverse()
 feature_steps=[]
 for step in range(max_step):
  feature_steps.append([x.name for x in sorted_features if x.step==step])
 print('order',order[:2],'max_step',max_step,'step feature counts',[len(x) for x in feature_steps])
 return feature_steps

ow_steps_names=build_feature_sorter(ow_order)
nether_steps_names=build_feature_sorter(nether_order)
end_steps_names=build_feature_sorter(end_order)
# placed closure should include all in steps for every dimension
for steps_names in [ow_steps_names, nether_steps_names, end_steps_names]:
 for step in steps_names:
  for n in step:
   if n not in used_pf:
    used_pf.add(n); add_pf(n)
    dst=OUT+'/data/vanilla/worldgen/placed_feature/'+n+'.json'; os.makedirs(os.path.dirname(dst),exist_ok=True); shutil.copyfile(pf_files[n], dst)
# copy newly discovered feature/provider fixtures
for n in used_feat:
 dst=OUT+'/data/vanilla/worldgen/feature/'+n+'.json'; os.makedirs(os.path.dirname(dst),exist_ok=True); shutil.copyfile(feat_files[n], dst)
for n in used_prov:
 dst=OUT+'/data/vanilla/worldgen/block_state_provider/'+n+'.json'; os.makedirs(os.path.dirname(dst),exist_ok=True); shutil.copyfile(prov_files[n], dst)
for n in tags:
 if n in tag_files:
  dst=OUT+'/data/vanilla/tags/block/'+n+'.json'; os.makedirs(os.path.dirname(dst),exist_ok=True); shutil.copyfile(tag_files[n], dst)
# global placed names sorted
placed_names=sorted(used_pf)
placed_gidx={n:i for i,n in enumerate(placed_names)}
ow_step_global=[[placed_gidx[n] for n in st] for st in ow_steps_names]
nether_step_global=[[placed_gidx[n] for n in st] for st in nether_steps_names]
end_step_global=[[placed_gidx[n] for n in st] for st in end_steps_names]
biome_names=sorted(biomes.keys())
def build_biome_features(order, steps_names):
 max_step_local=len(steps_names)
 out_all=[]
 for bname in biome_names:
  d=biomes[bname]
  if bname not in order:
   out_all.append([[] for _ in range(max_step_local)])
   continue
  out_steps=[]
  for si in range(max_step_local):
   step=d.get('features',[])
   names=[f.split(':')[1] for f in step[si]] if si < len(step) else []
   pos={name:i for i,name in enumerate(steps_names[si])}
   positions=sorted(set(pos[n] for n in names))
   out_steps.append(positions)
  out_all.append(out_steps)
 return out_all
biome_features=build_biome_features(ow_order, ow_steps_names)
nether_biome_features=build_biome_features(nether_order, nether_steps_names)
end_biome_features=build_biome_features(end_order, end_steps_names)
print('biome_features',len(biome_features),'placed names',len(placed_names))
# verify every placed feature used in steps copied
for n in sorted(used_pf):
 pass

# ---------------- generate feature_data.rs ----------------
def rust_str(s): return json.dumps(s)
lines=[]
lines.append('// Generated by tools/gen_features.py from Minecraft 26.4.1 worldgen data.')
lines.append('')
lines.append('pub(crate) static PLACED_NAMES: &[&str] = &[')
for n in placed_names: lines.append('    '+rust_str(n)+',')
lines.append('];')
lines.append('')
lines.append('pub(crate) fn placed_name_index(name: &str) -> Option<usize> {')
lines.append('    let name = name.strip_prefix("minecraft:").unwrap_or(name);')
lines.append('    PLACED_NAMES.binary_search(&name).ok()')
lines.append('}')
lines.append('')
def emit_steps(name, steps):
 lines.append(f'pub(crate) static {name}: &[&[u16]] = &[')
 for st in steps:
  lines.append('    &['+', '.join(str(x) for x in st)+'],')
 lines.append('];')
 lines.append('')
def emit_biome_steps(name, bfeatures, nsteps):
 lines.append(f'pub(crate) static {name}: &[&[&[u16]]] = &[')
 for bsteps in bfeatures:
  lines.append('    &[')
  for positions in bsteps:
   lines.append('        &['+', '.join(str(x) for x in positions)+'],')
  lines.append('    ],')
 lines.append('];')
 lines.append('')
emit_steps('FEATURE_STEPS', ow_step_global)
emit_biome_steps('BIOME_FEATURE_STEPS', biome_features, len(ow_step_global))
emit_steps('NETHER_FEATURE_STEPS', nether_step_global)
emit_biome_steps('NETHER_BIOME_FEATURE_STEPS', nether_biome_features, len(nether_step_global))
emit_steps('END_FEATURE_STEPS', end_step_global)
emit_biome_steps('END_BIOME_FEATURE_STEPS', end_biome_features, len(end_step_global))
# json include tables
for table_name, folder, names in [
 ('PLACED_JSON','placed_feature',placed_names),
 ('FEATURE_JSON','feature',sorted(used_feat)),
 ('PROVIDER_JSON','block_state_provider',sorted(used_prov)),
]:
 lines.append(f'pub(crate) static {table_name}: &[(&str, &str)] = &[')
 for n in names:
  lines.append('    ('+rust_str(n)+', include_str!("../../data/vanilla/worldgen/'+folder+'/'+n+'.json")),')
 lines.append('];')
 lines.append('')
open(OUT+'/src/generated/feature_data.rs','w').write('\n'.join(lines))
# save metadata
meta={'placed':placed_names,'features':sorted(used_feat),'providers':sorted(used_prov),'tags':sorted(tags),'steps':ow_step_global,'biome_features':biome_features,'nether_steps':nether_step_global,'end_steps':end_step_global}
open(ROOT+'/feature_meta.json','w').write(json.dumps(meta))
