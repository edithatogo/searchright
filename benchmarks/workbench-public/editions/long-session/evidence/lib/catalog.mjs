// SPDX-License-Identifier: Apache-2.0
import {create} from './store.mjs'
import {trials,families} from './trials.mjs'
import {sensitivity} from './sensitivity.mjs'
import {screening,cohortRelations} from './screening.mjs'
import {medicines} from './medicines.mjs'
function catalog(db){
  db.exec(`
  CREATE VIEW catalog AS
    SELECT id,'methods' AS project,label AS name,scope AS kind FROM trial
    UNION ALL SELECT d.id,'methods',t.label||' / '||d.outcome,'endpoint' FROM definition d JOIN trial t ON t.id=d.parent
    UNION ALL SELECT id,'rare',condition||' / '||site,scope FROM screening
    UNION ALL SELECT id,'atlas',us||' / '||substance,'regulatory' FROM medicine;
  CREATE VIEW relations AS
    SELECT report AS id,parent AS related,'includes trial' AS relation FROM family WHERE report<>parent
    UNION ALL SELECT id,parent,'alternative endpoint' FROM definition
    UNION ALL SELECT left_id,right_id,reason FROM overlap;
  CREATE VIEW connections AS
    SELECT id,related,relation,'out' AS direction FROM relations
    UNION ALL SELECT related,id,relation,'in' FROM relations;
  CREATE VIEW review AS
    SELECT id,'incorrect denominator risk' AS concern,caveat AS detail
    FROM screening WHERE condition='X-ALD' OR condition='Carrier screening'
    UNION ALL SELECT id,'unresolved source discrepancy',caveat FROM screening
      WHERE site IN ('Minnesota','Pennsylvania')
    UNION ALL SELECT id,'missing numerator',caveat FROM screening WHERE cases IS NULL
    UNION ALL SELECT id,'approximate denominator',caveat FROM screening
      WHERE precision='approximate' OR (condition='SMA' AND site='New York')
    UNION ALL SELECT id,'possible double counting',relation||' with '||related FROM connections
      WHERE relation<>'alternative endpoint'
    UNION ALL SELECT id,'incomplete structured estimate',note FROM trial WHERE estimate IS NULL
    UNION ALL SELECT id,'missing participant total',note FROM trial WHERE participants IS NULL
    UNION ALL SELECT id,'date qualification',date_note FROM medicine WHERE date_note IS NOT NULL
    UNION ALL SELECT id,'historical change',later_event FROM medicine WHERE later_event IS NOT NULL;
  `)
  if(db.prepare('select r.id from record r left join catalog c using(id) group by r.id having count(c.id)<>1').get())
    throw Error('Missing or overlapping classifications')
}
export const adapters=[trials,families,sensitivity,screening,cohortRelations,medicines,catalog]
export const openCatalog=()=>create(undefined,undefined,adapters)
export function summary(db){
  const q=s=>db.prepare(s).all()
  return {projects:q('select project,count(*) records from catalog group by project order by project'),
    editions:q('select input,packet,row_count,sha256 from edition order by input'),
    citations:q('select count(*) total,count(distinct url) distinct_urls from citation')[0],
    review:q('select concern,count(distinct id) records from review group by concern order by concern'),
    integrity:db.prepare('pragma integrity_check').get().integrity_check}
}
export function search(db,terms=[],project=null){
  if(project!==null&&!['rare','methods','atlas'].includes(project))throw Error('Unknown project')
  const words=terms.flatMap(s=>s.trim().toLowerCase().split(/\s+/)).filter(Boolean)
  return db.prepare(`select c.*,r.payload,(select count(*) from review w where w.id=c.id) as checks
    from catalog c join record r using(id) where (? is null or project=?)
    order by project,input,ordinal`).all(project,project).filter(r=>{
    const keys=[r.id,r.name,r.kind,...Object.values(JSON.parse(r.payload))].join(' ').toLowerCase()
    return words.every(s=>keys.includes(s))
  }).map(({payload,...view})=>view)
}
export function trace(db,id){
  const row=db.prepare('select * from catalog join provenance using(id) where id=?').get(id)
  if(!row)throw Error('Unknown record '+id)
  const table=row.project==='methods'?(row.kind==='endpoint'?'definition':'trial')
    :row.project==='rare'?'screening':'timeline'
  const get=sql=>db.prepare(sql).all(id)
  return {...row,payload:JSON.parse(row.payload),
    typed:db.prepare('select * from '+table+' where id=?').get(id),
    sources:get('select role,url from citation where id=? order by role'),
    relationships:get('select related,relation,direction from connections where id=? order by related'),
    checks:get('select concern,detail from review where id=? order by concern,detail')}
}
