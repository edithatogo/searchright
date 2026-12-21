// SPDX-License-Identifier: Apache-2.0
import {trace} from './catalog.mjs'
const topics={
  'pompe':{condition:'Pompe',links:[
    ['pairs:9','products:4','alglucosidase','alglucosidase alfa'],
    ['pairs:10','products:5','avalglucosidase','avalglucosidase alfa']
  ],question:'Do screening definitions distinguish later-onset disease? Compare comparator and follow-up before interpreting lung function.'},
  'sma':{condition:'SMA',links:[
    ['pairs:15','decisions:1','nusinersen','nusinersen'],
    ['pairs:16','decisions:1','nusinersen','nusinersen']
  ],question:'Which counts are referrals or confirmed cases? Keep age groups and motor assessment instruments separate.'},
  'cf':{links:[
    ['pairs:5','products:1','ivacaftor','ivacaftor'],
    ['pairs:6','products:1','ivacaftor','ivacaftor'],
    ['pairs:21','products:3','CF triple','elexacaftor + tezacaftor + ivacaftor'],
    ['pairs:22','products:3','CF triple','elexacaftor + tezacaftor + ivacaftor']
  ],question:'Which genotype, age group, background therapy and time point define the lung function comparison?'},
  'haemophilia':{links:[
    ['pairs:17','products:8','etranacogene','etranacogene dezaparvovec'],
    ['pairs:18','products:9','valoctocogene','valoctocogene roxaparvovec']
  ],question:'Which evidence measures bleeds and which measures factor activity? Check historical status and safety follow-up separately.'},
  'exa-cel':{links:[
    ['pairs:23','products:10','sickle cell','exagamglogene autotemcel'],
    ['pairs:24','products:10','thalassaemia','exagamglogene autotemcel']
  ],question:'Which original decisions covered which disease? Do not assign a first product date to every later indication.'}
}
export function dossier(db,topic){
  if(!Object.hasOwn(topics,topic))throw Error('Choose '+Object.keys(topics).join(', '))
  const item=topics[topic]
  const links=[],ids=new Set()
  for(const [report,product,label,substance] of item.links){
    const t=trace(db,report).typed,m=trace(db,product).typed
    if(!t.label.includes(label)||m.substance!==substance)throw Error('Topic mapping needs review '+topic)
    links.push({report,product,substance})
    ids.add(report);ids.add(product)
  }
  const risk=[]
  if(item.condition){
    const screening=db.prepare('select id from screening where condition=? order by id').all(item.condition)
    if(!screening.length)throw Error('Missing screening rows')
    for(const {id} of screening)ids.add(id)
    for(const row of db.prepare('select * from overlap order by left_id,right_id').all()){
      if(ids.has(row.left_id)&&ids.has(row.right_id))risk.push(row)
    }
  }
  const sources=[...ids].map(id=>{
    const r=trace(db,id)
    return {id,project:r.project,name:r.name,data:r.typed,sources:r.sources}
  })
  return {topic,question:item.question,links,overlap:risk,
      scope:'Curated topical links for reading only. No inference of common participants, treatment eligibility, approval evidence, reimbursement or effects across populations.',
      sources}
}
export function list(db){
  return Object.keys(topics).map(key=>{
    const x=dossier(db,key)
    return {topic:key,question:x.question,links:x.links.length,records:x.sources.length,
      projects:[...new Set(x.sources.map(r=>r.project))],overlapWarnings:x.overlap.length}
  })
}
