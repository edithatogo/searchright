// SPDX-License-Identifier: Apache-2.0
// Each non-empty membership pattern is an integer atom in a Venn diagram.
// A statement is a lower/upper bound on the sum of selected atoms.
import {array,distinct,fields,indexBy,integer,label,one,requireThat} from './core.mjs'

const locations=(n,mask)=>Array.from({length:n},(_,i)=>i).filter(i=>mask&(1<<i))
export function compileCohorts(model){
  fields(model,['reports','links'],['target','note'])
  const reports=array(model.reports,'reports',1)
  requireThat(reports.length<=8,'At most eight overlapping reports per problem')
  const ids=[...indexBy(reports,'reports').keys()]
  for(const r of reports){
    fields(r,['id','n','basis'],['source'])
    label(r.basis,'population basis')
    if(r.source!==undefined)label(r.source,'source')
    integer(r.n,'population',1)
  }
  const n=ids.length
  const appearances=integer(reports.reduce((s,r)=>s+r.n,0),'appearances',1)
  requireThat(appearances<2**42,'Population too large for safe integer arithmetic')
  function bits(keys,min=1){
    const set=distinct(array(keys,'report list',min),'report')
    let m=0
    for(const id of set){
      const p=ids.indexOf(id)
      requireThat(p>=0,'Unknown report '+id)
      m|=1<<p
    }
    return m
  }
  const target=bits(model.target===undefined?ids:model.target)
  const constraints=reports.map((r,i)=>({name:r.id,lo:r.n,hi:r.n,accept:m=>Boolean(m&(1<<i))}))
  const filters=[]
  for(const [i,l] of array(model.links,'links').entries()){
    fields(l,['type','sets','basis'],['min','max','source'])
    label(l.basis,'relationship basis')
    if(l.source!==undefined)label(l.source,'source')
    one(l.type,['subset','equal','disjoint','intersection','union'],'relationship')
    const mask=bits(l.sets,2)
    const first=1<<ids.indexOf(l.sets[0])
    const part=mask^first
    if(['subset','equal','disjoint'].includes(l.type)){
      requireThat(!('min' in l||'max' in l),'Bounds only apply to union or intersection')
      if(l.type==='subset'){
        requireThat(l.sets.length===2,'Provide child and parent for subset')
        filters.push(m=>!(m&first)||Boolean(m&part))
      }
      if(l.type==='equal') filters.push(m=>!(m&mask)||(m&mask)===mask)
      if(l.type==='disjoint') filters.push(m=>((m&mask)&((m&mask)-1))===0)
    }else{
      requireThat('min'in l||'max'in l,'Supply at least one bound')
      const lo='min'in l?integer(l.min,'minimum'):0
      const hi='max'in l?integer(l.max,'maximum'):appearances
      requireThat(lo<=hi&&hi<=appearances,'Invalid relationship range')
      const accept=l.type==='union'?m=>Boolean(m&mask):m=>(m&mask)===mask
      constraints.push({name:'link '+(i+1),lo,hi,accept})
    }
  }
  const atoms=[]
  for(let m=1;m<1<<n;m++){
    if(!filters.every(f=>f(m)))continue
    const columns=locations(n,m)
    const upper=Math.min(...columns.map(i=>reports[i].n))
    atoms.push({mask:m,sets:columns.map(i=>ids[i]),upper,counted:Boolean(m&target)})
  }
  const rows=constraints.map(({name,lo,hi,accept})=>({name,lo,hi,
    cols:atoms.flatMap(({mask},k)=>accept(mask)?[k]:[])}))
  // If one constraint is wholly contained in another, their difference also
  // bounds the remaining columns. Example: entrants minus retained participants.
  const initial=[...rows]
  for(const larger of initial)for(const smaller of initial){
    if(larger.cols.length<=smaller.cols.length||!smaller.cols.length)continue
    if(!smaller.cols.every(c=>larger.cols.includes(c)))continue
    rows.push({name:larger.name+' minus '+smaller.name,lo:Math.max(0,larger.lo-smaller.hi),
      hi:larger.hi-smaller.lo,cols:larger.cols.filter(c=>!smaller.cols.includes(c))})
  }
  const goal=atoms.flatMap((a,k)=>a.counted?[k]:[])
  const targetReports=locations(n,target).map(i=>reports[i])
  const ceiling=targetReports.reduce((s,r)=>s+r.n,0)
  const floor=Math.max(...targetReports.map(r=>r.n))
  return {atoms,rows,goal,ceiling,floor,ids,appearances,target:targetReports.map(r=>r.id)}
}
function sum(v,cols){let s=0;for(const c of cols)s+=v[c];return s}
function satisfy(rows,lo,hi){
  // Bound consistency for non-negative unit coefficients. Repeat until stable.
  let changed
  do{
    changed=false
    for(const r of rows){
      if(r.lo>r.hi)return false
      const a=sum(lo,r.cols),b=sum(hi,r.cols)
      if(a>r.hi||b<r.lo)return false
      for(const c of r.cols){
        const lower=Math.max(lo[c],r.lo-b+hi[c])
        const upper=Math.min(hi[c],r.hi-a+lo[c])
        if(lower>upper)return false
        if(lower!==lo[c]||upper!==hi[c])changed=true
        lo[c]=lower;hi[c]=upper
      }
    }
  }while(changed)
  return true
}
// Every selection of marginals covering all target atoms supplies an upper bound.
// A disjoint packing inside the target supplies a lower bound. These cuts avoid
// re-enumerating different arrangements with the same number of people.
function envelope({atoms,rows,goal,ids,floor,ceiling}){
  let low=floor,high=ceiling
  for(let subset=1;subset<1<<ids.length;subset++){
    const n=locations(ids.length,subset).reduce((s,k)=>s+rows[k].hi,0)
    if(n<high&&goal.every(k=>atoms[k].mask&subset))high=n
    if(n>low&&atoms.every(a=>{
      const m=a.mask&subset
      return !m||(a.counted&&(m&(m-1))===0)
    }))low=n
  }
  for(const row of rows){
    if(row.cols.every(c=>atoms[c].counted))low=Math.max(low,row.lo)
    if(goal.every(c=>row.cols.includes(c)))high=Math.min(high,row.hi)
  }
  return {floor:low,ceiling:high}
}

function optimise(model,sense,limit){
  const {atoms,rows,goal}=model
  const {ceiling,floor}=envelope(model)
  if(ceiling<floor)return {status:'infeasible',incumbent:null,nodes:0}
  let incumbent=null,nodes=0
  const maximise=sense==='max'
  const stack=[{lo:atoms.map(()=>0),hi:atoms.map(a=>a.upper)}]
  const order=atoms.map((_,k)=>k).sort((a,b)=>{
    if(atoms[a].counted!==atoms[b].counted)return atoms[a].counted?-1:1
    const d=atoms[a].sets.length-atoms[b].sets.length
    return maximise?d:-d
  })
  while(stack.length){
    if(incumbent?.value===(maximise?ceiling:floor))break
    if(nodes>=limit)return {status:'limit',incumbent,nodes}
    const {lo,hi}=stack.pop()
    nodes++
    const cut={cols:goal,lo:floor,hi:ceiling}
    if(incumbent){
      if(maximise)cut.lo=incumbent.value+1
      else cut.hi=incumbent.value-1
    }
    if(!satisfy([...rows,cut],lo,hi))continue
    const col=order.find(c=>hi[c]>lo[c])
    if(col===undefined){
      const value=sum(lo,goal)
      const witness=atoms.flatMap((a,c)=>lo[c]?[{members:a.sets,n:lo[c]}]:[])
      incumbent={value,witness}
      continue
    }
    const mid=Math.floor((lo[col]+hi[col])/2)
    const top=[...hi],bottom=[...lo]
    top[col]=mid;bottom[col]=mid+1
    // Visit wider shared atoms first for the minimum and singletons for the maximum.
    stack.push({lo,hi:top},{lo:bottom,hi})
  }
  return {status:incumbent?'optimal':'infeasible',incumbent,nodes}
}
export function verifyWitness(model,{value,witness}){
  // Direct check of the concrete construction against the stated counts and relationships.
  const ids=new Set(model.reports.map(r=>r.id))
  const keys=new Set()
  for(const a of array(witness,'witness',1)){
    fields(a,['members','n'])
    integer(a.n,'atom count',1)
    const members=distinct(array(a.members,'members',1))
    requireThat(members.every(k=>ids.has(k)),'Unknown membership')
    const key=JSON.stringify([...members].sort())
    requireThat(!keys.has(key),'Duplicate witness atom')
    keys.add(key)
  }
  function total(test){return witness.reduce((s,a)=>s+(test(a.members)?a.n:0),0)}
  const any=sets=>total(m=>sets.some(x=>m.includes(x)))
  const all=sets=>total(m=>sets.every(x=>m.includes(x)))
  for(const r of model.reports)requireThat(any([r.id])===r.n,'Marginal count mismatch '+r.id)
  for(const t of model.links){
    const [a,b]=t.sets
    if(t.type==='subset')requireThat(all([a,b])===any([a]),'Subset violated')
    else if(t.type==='equal')requireThat(all(t.sets)===any(t.sets),'Equality violated')
    else if(t.type==='disjoint')requireThat(!total(m=>t.sets.filter(s=>m.includes(s)).length>1),'Disjointness violated')
    else {
      const n=t.type==='union'?any(t.sets):all(t.sets)
      requireThat(n>=(t.min??0)&&n<=(t.max??Infinity),'Overlap bound violated')
    }
  }
  requireThat(value===any(model.target??[...ids]),'Wrong union size')
  return true
}

export function bounds(model,{limit=50000}={}){
  integer(limit,'search limit',1)
  const problem=compileCohorts(model)
  const {target,atoms,ceiling,floor}=problem
  const a=optimise(problem,'min',limit)
  const b=a.status==='infeasible'?null:optimise(problem,'max',limit)
  for(const x of [a,b])if(x?.incumbent)verifyWitness(model,x.incumbent)
  const status=a.status==='infeasible'||b?.status==='infeasible'?'infeasible':
    a.status==='limit'||b.status==='limit'?'unresolved':'exact'
  return {target,appearances:ceiling,patterns:atoms.length,status,
    range:status==='exact'?[a.incumbent.value,b.incumbent.value]:null,
    repeats:status==='exact'?[ceiling-b.incumbent.value,ceiling-a.incumbent.value]:null,
    marginalEnvelope:[floor,ceiling],min:a,max:b,
    note:'An integer witness describes possible membership counts under the supplied assumptions. It does not identify any individual. Repeats count appearances beyond the first.'}
}
