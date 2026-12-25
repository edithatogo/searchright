// SPDX-License-Identifier: Apache-2.0
import {array,distinct,fields,integer,label,requireThat} from './core.mjs'

// Aggregate information only. a,b,c are three (possibly overlapping)
// subsets of ONE enumerated parent. ab, ac and bc INCLUDE abc.
// Once the three pairwise counts are fixed, each of eight Venn cells is
// affine in the triple count. Optimise at interval endpoints, not rosters.
export function three(x){
 fields(x,['parent','sets'],['pairs'])
 const n=integer(x.parent,'parent',1)
 requireThat(n<2**50,'Parent too large')
 requireThat(array(x.sets,'sets').length===3,'Provide three subsets')
 distinct(x.sets.map(s=>label(fields(s,['label','n']).label)))
 const [a,b,c]=x.sets.map(s=>integer(s.n))
 requireThat(Math.max(a,b,c)<=n,'Impossible subset')
 const bounds={ab:[a,b],ac:[a,c],bc:[b,c]}
 const pairs=fields(x.pairs??{},[],Object.keys(bounds))
 const ranges=Object.keys(bounds).map(k=>{
   const [s,t]=bounds[k],l=Math.max(0,s+t-n),h=Math.min(s,t)
   if(!Object.hasOwn(pairs,k))return [l,h]
   const p=fields(pairs[k],['count','basis'])
   label(p.basis,'constraint evidence')
   const m=integer(p.count)
   requireThat(l<=m&&m<=h,'Impossible pair '+k)
   return [m,m]
 })
 let work=1
 for(const [l,h] of ranges)work*=h-l+1
 requireThat(work<=1e6,'Too many combinations. Supply known pair counts or choose smaller cohorts.')
 const [[ll,lh],[ml,mh],[rl,rh]]=ranges
 const out={}
 let feasible=0
 for(let ab=ll;ab<=lh;ab++)for(let ac=ml;ac<=mh;ac++)for(let bc=rl;bc<=rh;bc++){
   const u=a+b+c-ab-ac-bc
   const low=Math.max(0,ab+ac-a,ab+bc-b,ac+bc-c),high=Math.min(ab,ac,bc,n-u)
   if(low>high)continue
   feasible+=high-low+1
   for(const abc of low===high?[low]:[low,high]){
     const cells={abc,abOnly:ab-abc,bcOnly:bc-abc,acOnly:ac-abc,aOnly:a-ab-ac+abc,
       bOnly:b-ab-bc+abc,cOnly:c-ac-bc+abc,none:n-u-abc}
     const metrics={...cells,ab,ac,bc,any:u+abc,atLeastTwo:ab+ac+bc-2*abc}
     for(const [k,v] of Object.entries(metrics)){
       const z=out[k]??={min:v,max:v,atMin:cells,atMax:cells}
       if(v<z.min){z.min=v;z.atMin=cells}
       if(v>z.max){z.max=v;z.atMax=cells}
     }
   }
 }
 requireThat(feasible>0,'No joint table satisfies the supplied margins')
 return {sets:x.sets,feasibleTables:feasible,bounds:out,
  note:'Entries follow the supplied subset order a, b, c. Each bound has an attainable aggregate table. Different extremes may require different tables. Unknown linkage is not independence.'}
}
