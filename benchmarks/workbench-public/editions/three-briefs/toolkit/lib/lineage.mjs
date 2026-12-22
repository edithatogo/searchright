// SPDX-License-Identifier: Apache-2.0
// A node denotes a specifically defined arm. Edges reference the existing node
// when the same arm contributes to more than one reported comparison.
function count(n){
 if(!Number.isSafeInteger(n)||n<1)throw Error('Missing or invalid arm size')
 return n
}
export function lineage({trials,comparisons}){
 const registry=new Map(),arms=new Map(),contrasts=new Set(),uses=new Map()
 for(const t of trials){
   if(!t.id||registry.has(t.id)||!t.arms.length||!t.basis||!t.source)throw Error('Missing or repeated trial')
   registry.set(t.id,t)
   let sum=0
   for(const a of t.arms){
     if(!a.id||arms.has(a.id))throw Error('Ambiguous arm')
     sum+=count(a.n)
     arms.set(a.id,{...a,study:t.id,basis:t.basis})
     uses.set(a.id,[])
   }
   if(sum!==count(t.n))throw Error('Arm totals differ from cohort '+t.id)
 }
 const results=[]
 for(const r of comparisons){
   if(!r.id||contrasts.has(r.id)||!r.outcome)throw Error('Missing or repeated comparison')
   contrasts.add(r.id)
   if(r.left===r.right||!arms.has(r.left)||!arms.has(r.right))throw Error('Two known arms required')
   const a=arms.get(r.left),b=arms.get(r.right)
   if((a.study!==b.study)!==r.external)throw Error('External status disagrees with source studies')
   for(const id of [r.left,r.right])uses.get(id).push(r.id)
   results.push({...r,sourceStudies:[...new Set([a.study,b.study])],sizes:[a.n,b.n]})
 }
 const used=[...arms.values()].filter(a=>uses.get(a.id).length)
 const repeated=used.filter(a=>uses.get(a.id).length>1).map(a=>({...a,uses:uses.get(a.id)}))
 const appearances=used.reduce((n,a)=>n+a.n*uses.get(a.id).length,0)
 const countedOnce=used.reduce((n,a)=>n+a.n,0)
 return {comparisons:results,repeated,appearances,countedOnce,excess:appearances-countedOnce,
    outside:[...arms.values()].filter(a=>!uses.get(a.id).length),
    note:'Counts are arm memberships in the supplied comparisons. They may include repeated people. An external control does not become a concurrently randomised arm.'}
}
export function toLinks(bundle){
 const links=[]
 for(const r of lineage(bundle).comparisons.filter(x=>x.external)){
   const [a,b]=r.sourceStudies
   links.push([a,b,'external comparator in '+r.id,'group'])
 }
 return links
}
