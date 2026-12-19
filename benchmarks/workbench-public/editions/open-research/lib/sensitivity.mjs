// SPDX-License-Identifier: Apache-2.0
import {bounds} from './cohorts.mjs'
import {requireThat,array,indexBy} from './core.mjs'
const run=(model,options)=>{
  const {status,range,min,max}=bounds(model,options)
  return {status,range,nodes:min.nodes+(max?.nodes??0)}
}
function selected(model,indices){return {...model,links:indices.map(i=>model.links[i])}}
export function sensitivity(model,options){
  const baseline=run(model,options)
  const indices=model.links.map((_,i)=>i)
  const omissions=indices.map(i=>{
    const value=run(selected(model,indices.filter(x=>x!==i)),options)
    let change=null
    if(value.range&&baseline.range){
      const extraBelow=baseline.range[0]-value.range[0],extraAbove=value.range[1]-baseline.range[1]
      requireThat(extraBelow>=0&&extraAbove>=0,'Invalid expansion after removing an assumption')
      change={extraBelow,extraAbove}
    }
    return {drop:i,assumption:model.links[i],...value,change}
  })
  let conflict=null
  if(baseline.status==='infeasible'){
    // A deletion filter yields one irreducible conflict, not necessarily the shortest.
    // A timed-out subproblem prevents an irreducibility claim.
    let remaining=indices
    for(const i of indices){
      const trial=remaining.filter(x=>x!==i)
      const r=run(selected(model,trial),options)
      if(r.status==='infeasible')remaining=trial
    }
    const repairs=remaining.map(i=>({drop:i,...run(selected(model,remaining.filter(x=>x!==i)),options)}))
    conflict={indices:remaining,irreducible:repairs.every(x=>x.status==='exact'),repairs}
  }
  return {baseline,omissions,conflict,
    note:'Indices start at zero. Single removals test sensitivity to recorded constraints. A redundant link can still be scientifically correct.'}
}
export function historicalExamples(registry){
  const get=(id,expected)=>{const r=registry.rows.get(id)
    requireThat(r&&r.reported_n===expected&&r.links.length,'Previous count changed for '+id)
    return r}
  const f=get('prior/M2.1',5734),g=get('prior/M2.2',7437),combined=get('prior/M2.3',null)
  const sim=get('prior/R1.4',594),apollo=get('legacy/pairs:11',225),helios=get('current/R2.2',164)
  const extract=(s,re)=>{const m=s.match(re);requireThat(m,'Inspect earlier extraction');return Number(m[1])}
  const report=(id,n,basis,parent)=>({id,n,basis,source:parent.id})
  const link=(type,sets,basis,source,options={})=>({type,sets,basis,source:source.id,...options})
  const control=extract(helios.basis,/placebo (\d+)/),active=extract(helios.basis,/(\d+) vutrisiran/)
  const p=extract(combined.basis,/(\d+) analysed/)
  const F=extract(f.basis,/(\d+) analysed/),G=extract(g.basis,/(\d+) analysed/)
  requireThat(p===F+G,'Earlier pooled analysis changed')
  const x=extract(sim.basis,/across (\d+)/),y=extract(sim.basis,/and (\d+)/)
  const cases=[
    {id:'SIMPLIFY',model:{
      reports:[report('saline',x,'assignments',sim),report('dornase',y,'assignments',sim)],
      links:[link('union',['saline','dornase'],'Distinct randomised people across both studies',sim,
        {min:sim.reported_n,max:sim.reported_n})],
      note:'Assume at most one assignment in each component trial per person.'}},
    {id:'APOLLO',model:{
      reports:[report('drug',apollo.reported_n-control,'assigned active group',apollo),
        report('placebo',control,'assigned control group',apollo),
        report('vutrisiran',active,'assigned active group',helios),
        report('external',control,'external comparator',helios)],
      links:[link('disjoint',['drug','placebo'],'Separate arms under randomisation',apollo),
        link('equal',['placebo','external'],'Same control group',helios)],
      note:'The 42-person reference arm is outside these comparisons. No cross-study disjointness assumed.'}},
    {id:'FIDELITY',model:{
      reports:[report('A',F,'included in primary analysis',f),report('B',G,'included in primary analysis',g),
        report('pooled',p,'pooled analysis',combined)],
      links:[link('subset',['A','pooled'],'Included parent analysis set',combined),
        link('subset',['B','pooled'],'Included parent analysis set',combined)],
      note:'The pooled total is interpreted as unique people for this illustration. Without person linkage the total is an assumption. Parent assignments are outside this count.'}}
  ]
  return indexBy(array(cases))
}
