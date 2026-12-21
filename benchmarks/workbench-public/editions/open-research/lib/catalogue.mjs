// SPDX-License-Identifier: Apache-2.0
import {baseline} from './provenance.mjs'
import {requireThat,ordered,distinct} from './core.mjs'
import {graph,policies,contamination} from './dependencies.mjs'
import {folds} from './folds.mjs'

export function historyGraph(rows=baseline()){
 const nodes=[],links=[]
 for(const r of rows){
   nodes.push({id:r.id,title:r.name,project:r.project,edition:r.id.split('/')[0],urls:ordered(r.links)})
   for(const edge of r.related){
     if(edge.related<r.id||edge.reason==='shared source')continue
     const type=!edge.binds?'topic':edge.reason.startsWith('external comparator')?'shared control':
       edge.reason.startsWith('FIDELITY')?'pooled':'historic family'
     links.push({from:r.id,to:edge.related,type,basis:edge.reason})
   }
 }
 const g=graph(nodes,links,'recorded')
 for(const row of rows){
   const expected=ordered(row.group.map(r=>r.id))
   const actual=g.lookup.get(row.id).members
   requireThat(expected.join('\n')===actual.join('\n'),'Unexpected dependency change for '+row.id)
 }
 return {nodes,links}
}

export function analyseGraph(nodes,links,newEdition='current'){
 const prior=nodes.filter(x=>x.edition!==newEdition).map(x=>x.id)
 const current=nodes.filter(x=>x.edition===newEdition).map(x=>x.id)
 requireThat(current.length,'No matching edition')
 const audits=[]
 for(const policy of Object.keys(policies)){
   const g=graph(nodes,links,policy)
   const audit=contamination(g,prior,current)
   audits.push({policy,groups:g.groups.length,active:g.active.length,excluded:g.excluded.length,
     held:current.length,blocked:audit.blocked.length,candidates:audit.candidates.length,
     candidateGroups:ordered(audit.candidates.map(x=>g.lookup.get(x).key)).length,
     paths:audit.leaks})
 }
 return audits
}

export function benchmarkPartition(newEdition='current',n=5){
 const {nodes,links}=historyGraph()
 const hold=nodes.filter(x=>x.edition!==newEdition).map(x=>x.id)
 const g=graph(nodes,links)
 const split=folds(g,{n,hold})
 const reserved=distinct(split.partitions.flatMap(x=>x.ids),'test IDs')
 return {newEdition,total:g.idx.size,groups:g.groups.length,priorExamples:hold.length,
   retained:reserved.length,newBlocked:split.unused.filter(id=>!hold.includes(id)),
   splits:split.partitions,
   description:'Fold allocation for candidate evaluation only. The earlier public records have been seen. Use fresh questions for prospective evaluation.'}
}
